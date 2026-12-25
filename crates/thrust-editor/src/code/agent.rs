use super::*;

pub struct Agent {
    orders: Sender<Value>,
    answers: Receiver<Value>,
    pub paused: bool,
    pub state: Value,
}

impl Agent {
    pub(super) fn attach(endpoint: PathBuf) -> Self {
        let (orders, waiting) = channel::<Value>();
        let (tell, answers) = channel();
        thread::spawn(move || {
            let Ok(mut client) = Client::connect(&endpoint) else {
                return;
            };
            while let Ok(order) = waiting.recv() {
                let answer = client
                    .request(&order)
                    .unwrap_or_else(|error| json!({ "error": { "message": error.message } }));
                if tell.send(answer).is_err() {
                    break;
                }
            }
        });
        let agent = Self {
            orders,
            answers,
            paused: true,
            state: Value::Null,
        };
        agent.ask(json!({ "do": "time", "action": "status" }));
        agent
    }

    pub fn ask(&self, request: Value) {
        let _ = self.orders.send(request);
    }

    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
        let action = if paused { "pause" } else { "resume" };
        self.ask(json!({ "do": "time", "action": action }));
        self.ask(json!({ "do": "time", "action": "status" }));
    }

    pub fn step(&mut self) {
        self.paused = true;
        self.ask(json!({ "do": "time", "action": "step", "count": 1 }));
        self.ask(json!({ "do": "time", "action": "status" }));
    }

    pub(super) fn poll(&mut self) -> bool {
        let last = self.answers.try_iter().last();
        let news = last.is_some();
        if let Some(last) = last {
            let running = last.pointer("/ok/running").or_else(|| last.get("running"));
            if let Some(running) = running.and_then(Value::as_bool) {
                self.paused = !running;
            }
            self.state = last;
        }
        news
    }
}
