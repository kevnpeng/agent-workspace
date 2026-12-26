use crate::{next_line, output};
use std::{env, fs, mem, path::Path, process};

pub struct Session {
    id: String,
    earlier_requests: String,
    requests: String,
}

impl Session {
    pub fn open() -> Self {
        let Some(id) = argument("--resume") else {
            return Self::new(format!("claude-{}", process::id()));
        };
        if !Path::new(&id).exists() {
            refuse(&id);
        }
        Self {
            requests: fs::read_to_string(&id).expect("the session is text"),
            ..Self::new(id)
        }
    }

    fn new(id: String) -> Self {
        Self {
            id,
            earlier_requests: String::new(),
            requests: String::new(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn earlier_requests(&self) -> &str {
        &self.earlier_requests
    }

    pub fn remember(&mut self, request: &str) {
        let requests = format!("{}{request}. ", self.requests);
        self.earlier_requests = mem::replace(&mut self.requests, requests);
        self.save();
    }

    pub fn clear(&mut self) {
        *self = Self::new(format!("{}-cleared", self.id));
        self.save();
    }

    fn save(&self) {
        fs::write(&self.id, &self.requests).expect("the folder is writable");
    }
}

pub fn argument(name: &str) -> Option<String> {
    env::args().skip_while(|argument| argument != name).nth(1)
}

fn refuse(unknown: &str) -> ! {
    next_line();
    let problem = format!("No conversation found with session ID: {unknown}");
    output::refuse(&problem);
    eprintln!("{problem}");
    while next_line().is_some() {}
    process::exit(1);
}
