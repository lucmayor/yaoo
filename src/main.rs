use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::File;
use std::io::{self, BufReader, prelude::*};
use std::net::TcpStream;
use std::num::ParseIntError;
use std::ptr::read;
use std::str::FromStr;
use std::string::FromUtf8Error;
use std::time::Duration;
use thiserror::Error;

#[derive(Deserialize, Debug, Clone)]
struct Settings {
    connect_server: String,
    inactive_file_loc: String,
}

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// user comment
    comment: Vec<String>,

    /// task flag
    #[arg(short, long)]
    task: bool,

    /// reminder flag
    #[arg(short, long)]
    reminder: bool,

    /// any additional tags
    #[arg(long)]
    tags: Vec<String>,

    /// don't run cached entries
    #[arg(long, default_value = "false")]
    run_cached: bool,
}

#[derive(Serialize, Deserialize, Debug)]
struct Request {
    r#type: Type,
    info: String,
    timestamp: i64,
    tags: Vec<String>,
}

impl ToString for Request {
    fn to_string(&self) -> String {
        let mut output_str = String::new();

        output_str.push_str(&self.r#type.to_string());
        output_str.push(';');
        output_str.push_str(&self.info.to_owned());
        output_str.push(';');
        output_str.push_str(&self.timestamp.to_string());
        output_str.push(';');
        for i in &self.tags {
            output_str.push_str(&i);
            output_str.push(',');
        }

        output_str
    }
}

#[derive(Serialize, Deserialize, Debug)]
enum Type {
    Comment,
    Task,
    Reminder,
}

impl ToString for Type {
    fn to_string(&self) -> String {
        match self {
            Type::Comment => "c".to_owned(),
            Type::Task => "t".to_owned(),
            Type::Reminder => "r".to_owned(),
        }
    }
}

impl FromStr for Type {
    type Err = crate::YaooError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "t" => Ok(Type::Task),
            "r" => Ok(Type::Reminder),
            "c" => Ok(Type::Comment),
            _ => Err(YaooError::Structures),
        }
    }
}

#[derive(Error, Debug)]
enum YaooError {
    #[error("Conversion error")]
    FromUTF8(#[from] FromUtf8Error),
    #[error("Parse Int Error")]
    ParseInt(#[from] ParseIntError),
    #[error("IO error")]
    IO(#[from] io::Error),
    #[error("Serde error")]
    Serde(#[from] serde_json::Error),
    #[error("Structurization error")]
    Structures,
    #[error("Generic unknown error")]
    Unknown,
}

fn main() -> Result<(), YaooError> {
    let cli = Args::parse();

    if cli.reminder && cli.task {
        panic!("ERROR: Only one flag may be used at a time!");
    }

    let settings_file = File::open("settings.json")?;
    let reader = BufReader::new(settings_file);
    let res: Settings = serde_json::from_reader(reader)?;

    let connection_addr: String = if res.connect_server == "" {
        "127.0.0.1"
    } else {
        &res.connect_server
    }
    .to_owned()
        + ":6769";

    let timestamp: i64 = chrono::Local::now().timestamp();

    let mut input = String::new();
    let _ = cli
        .comment
        .iter()
        .for_each(|f| input.push_str(&(f.to_owned() + " ")));

    let req: Request = Request {
        r#type: {
            if cli.task {
                Type::Task
            } else if cli.reminder {
                Type::Reminder
            } else {
                Type::Comment
            }
        },
        info: input.trim().to_owned(),
        timestamp,
        tags: cli.tags,
    };

    if let Ok(stream) = TcpStream::connect(connection_addr) {
        // able to connect to the main server
        let _ = stream.set_write_timeout(Some(Duration::new(5, 0)));
        let _ = stream.set_read_timeout(Some(Duration::new(5, 0)));

        let success: bool = match write_to_stream(&stream, &req, res.clone()) {
            Ok(_) => true,
            Err(_) => false,
        };

        if cli.run_cached && success {
            // TODO: use inactive file loc from settings
            let cached_file = File::open("cached.txt")?;
            let buf = BufReader::new(cached_file).lines();

            let mut completed: bool = true;
            for li in buf.map_while(Result::ok) {
                // [type];[comment];[timestamp];[tags]
                let line_break: Vec<&str> = li.split(';').collect();
                let modeled: Request = Request {
                    r#type: Type::from_str(line_break[0])?,
                    info: line_break[1].to_owned(),
                    timestamp: i64::from_str(line_break[2])?,
                    tags: line_break[3].split(',').map(|f| f.to_owned()).collect(),
                };

                match write_to_stream(&stream, &modeled, res.clone()) {
                    Ok(_) => {
                        continue;
                    }
                    Err(_) => {
                        // rewrite current to file to file.
                        println!("ERROR: Stream writing failed, attempting to save last.");
                        let _ = local_save(&modeled, res.clone());
                        completed = false;
                        break;
                    }
                }
            }

            if completed {
                // delete cached file
            }
        } else {
            if !success {
                println!("ERROR: Failed to write initially; skipping attempts to do cached run");
            }
        }
    } else {
        // failed to connect; cache locally. processes per run
        println!("ERROR: Failed to connect initially; caching entry locally.");
        let _ = local_save(&req, res);
    }

    Ok(())
}

fn write_to_stream(mut stream: &TcpStream, req: &Request, set: Settings) -> Result<(), YaooError> {
    let request_str = serde_json::to_string(&req)?;
    let data = request_str.as_bytes();
    let data_size = (data.len() as u32).to_be_bytes();

    let _db_stream = stream.write_all(&data_size);
    let _data_stream = stream.write_all(&data);
    let flush_result = stream.flush();

    match flush_result {
        Ok(_) => {
            println!("SUCCESS: Wrote {} to stream.", req.info);
        }
        Err(e) => {
            println!(
                "ERROR: Could not write to stream! See: {}.\nUsing local save fallback.",
                e.to_string()
            );
            let _ = local_save(req, set);
        }
    }

    // readback from stream
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let len: u32 = u32::from_be_bytes(len_buf);

    let mut read_buffer: Vec<u8> = vec![0u8; len as usize];
    stream.read_exact(&mut read_buffer)?;
    let res = String::from_utf8(read_buffer)?;
    let response: Value = serde_json::from_str(&res)?;

    if response["status"] == 200 {
        Ok(())
    } else {
        Err(YaooError::Unknown)
    }
}

fn local_save(req: &Request, set: Settings) -> Result<(), YaooError> {
    // failed to connect; cache locally. processes per run

    // save in same location
    let inactive_loc = if set.inactive_file_loc.ends_with("/") || set.inactive_file_loc == "" {
        set.inactive_file_loc + "cached.txt"
    } else {
        set.inactive_file_loc + "/cached.txt"
    };

    let mut file = File::options()
        .append(true)
        .create(true)
        .open(inactive_loc)?;
    match writeln!(&mut file, "{}", req.to_string()) {
        Ok(_) => {
            println!("SUCCESS (LOCAL): Printed {} to file.", req.info);
        }
        Err(e) => {
            panic!(
                "ERROR: Failed to connect & failed to write with error {}. Get a pen and paper!\n{}",
                e.to_string(),
                req.to_string()
            );
        }
    }

    Ok(())
}

// yaoo [notepad]
// yaoo -t [task task] in [time]
// yaoo -t [task task] // no time req.
// yaoo -r [reminder] in [time]
