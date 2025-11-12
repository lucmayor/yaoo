use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use std::fs::{File, read};
use std::io::{self, BufReader, prelude::*};
use std::net::TcpStream;
use std::time::Duration;

#[derive(Deserialize, Debug)]
struct Settings {
    connect_server: String,
    inactive_file_loc: String,
}

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// user comment
    #[arg(short, long)]
    comment: String,

    /// task flag
    #[arg(short, long)]
    task: bool,

    /// reminder flag
    #[arg(short, long)]
    reminder: bool,

    /// time to be reminded or finish by
    #[arg(short, long)]
    time: Option<String>,

    /// any additional tags
    #[arg(short, long)]
    tags: Vec<String>,

    /// don't run cached entries
    #[arg(short, long)]
    run_cached: bool,
}

#[derive(Serialize, Deserialize, Debug)]
struct Request {
    r#type: Type,
    info: String,
    timestamp: i64,
    tags: Vec<String>,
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

#[derive(Error, Debug)]
enum YaooError {
    #[error("IO error")]
    IO(#[from] io::Error),
    #[error("Serde error")]
    Serde(#[from] serde_json::Error),
    #[error("Generic unknown error")]
    Unknown
}

fn main() -> std::io::Result<()> {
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
        info: cli.comment,
        timestamp,
        tags: cli.tags,
    };

    if let Ok(mut stream) = TcpStream::connect(connection_addr) {
        // able to connect to the main server
        let _ = stream.set_write_timeout(Some(Duration::new(5, 0)));
        let _ = stream.set_read_timeout(Some(Duration::new(5, 0)));

        let success: bool = match write_to_stream(stream, req, res) {
            Ok(_) => true,
            Err(_) => false,
        };

        if cli.run_cached && success {
            // load cached.txt, individually write
        } else {
            if !success {
                println!("ERROR: Skipping cached run.");
            }
        }
    } else {
        // failed to connect; cache locally. processes per run

        let inactive_loc = if res.inactive_file_loc.ends_with("/") {
            res.inactive_file_loc + "cached.txt"
        } else {
            res.inactive_file_loc + "/cached.txt"
        };

        let mut file = File::options()
            .append(true)
            .create(true)
            .open(inactive_loc)?;
        match writeln!(&mut file, "") {
            Ok(_) => {}
            Err(_) => {
                panic!("ERROR: Failed to connect & failed to write.")
            }
        }
    }

    Ok(())
}

fn write_to_stream(mut stream: TcpStream, req: Request, set: Settings) -> Result<(), YaooError> {
    let request_str = serde_json::to_string(&req)?;
    let data = request_str.as_bytes();
    let stream_result = stream.write(&data);

    match &stream_result {
        Ok(_) => {}
        Err(e) => {
            println!(
                "ERROR: Could not write to stream! See: {}.\nUsing local save fallback.",
                e.to_string()
            );
            let _ = local_save(req, set);
        }
    }

    // readback from stream
    let mut read_buffer = String::new();
    stream.read_to_string(&mut read_buffer)?;
    let response: Value = serde_json::from_str(&read_buffer)?;
    if response["status"] == 200 {
        Ok(())
    } else {
        Err(YaooError::Unknown)
    }

}

fn local_save(req: Request, set: Settings) -> Result<(), YaooError> {
    // failed to connect; cache locally. processes per run

    let inactive_loc = if set.inactive_file_loc.ends_with("/") {
        set.inactive_file_loc + "cached.txt"
    } else {
        set.inactive_file_loc + "/cached.txt"
    };

    let mut file = File::options()
        .append(true)
        .create(true)
        .open(inactive_loc)?;
    match writeln!(&mut file, "") {
        Ok(_) => {}
        Err(_) => {
            panic!("ERROR: Failed to connect & failed to write.")
        }
    }

    Ok(())
}

// yaoo [notepad]
// yaoo -t [task task] in [time]
// yaoo -t [task task] // no time req.
// yaoo -r [reminder] in [time]
