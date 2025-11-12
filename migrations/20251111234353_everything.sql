CREATE TABLE comments (
    id INTEGER PRIMARY KEY,
    comment TEXT NOT NULL,
    publish_time TEXT,
    received_time TEXT,
);

CREATE TABLE tasks (
    id INTEGER PRIMARY KEY,
    comment TEXT NOT NULL,
    time INTEGER,
    publish_time TEXT,
    received_time TEXT,
);

CREATE TABLE reminders (
    id INTEGER PRIMARY KEY,
    comment TEXT NOT NULL,
    time INTEGER NOT NULL,
    publish_time TEXT,
    received_time TEXT,
);

-- id: id in respective table.
-- folder: 'tasks', 'comments', 'reminders'
CREATE TABLE tags (
    id INTEGER,
    folder TEXT,
    tag TEXT,
);