//! One WebSocket to the relay, as text messages in and out that never block. On the desktop
//! a thread of its own runs a `tungstenite` socket; in the browser it is the page's WebSocket.
//! Both look the same from outside.
#![allow(clippy::disallowed_types)]

/// What came in on the socket.
pub enum Incoming {
    Text(String),
    /// The socket closed, and why.
    Closed(String),
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::Socket;
#[cfg(target_arch = "wasm32")]
pub use web::Socket;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Incoming;
    use std::io::ErrorKind;
    use std::net::TcpStream;
    use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
    use std::time::Duration;
    use tungstenite::stream::MaybeTlsStream;
    use tungstenite::{Message, WebSocket};

    pub struct Socket {
        outgoing: Sender<String>,
        incoming: Receiver<Incoming>,
    }

    impl Socket {
        /// Opens the socket, waiting until it is open or has failed.
        pub fn connect(url: &str) -> Result<Self, String> {
            let (socket, _) = tungstenite::connect(url).map_err(|error| format!("cannot reach {url}: {error}"))?;
            // Short reads, so that the thread can also send while nothing comes in.
            let tcp: &TcpStream = match socket.get_ref() {
                MaybeTlsStream::Plain(stream) => stream,
                MaybeTlsStream::Rustls(stream) => stream.get_ref(),
                _ => return Err("unexpected kind of connection".into()),
            };
            tcp.set_read_timeout(Some(Duration::from_millis(5))).map_err(|error| error.to_string())?;
            tcp.set_nodelay(true).map_err(|error| error.to_string())?;
            let (outgoing, to_send) = mpsc::channel();
            let (received, incoming) = mpsc::channel();
            std::thread::Builder::new().name("online".into()).spawn(move || pump(socket, &to_send, &received)).map_err(|error| error.to_string())?;
            Ok(Self { outgoing, incoming })
        }

        pub fn send(&self, text: String) {
            // A closed socket says so through `poll`.
            let _ = self.outgoing.send(text);
        }

        /// Everything that has come in since the last poll.
        pub fn poll(&self) -> Vec<Incoming> {
            self.incoming.try_iter().collect()
        }
    }

    fn pump(mut socket: WebSocket<MaybeTlsStream<TcpStream>>, to_send: &Receiver<String>, received: &Sender<Incoming>) {
        let why = loop {
            match to_send.try_recv() {
                Ok(text) => {
                    if let Err(error) = socket.send(Message::text(text)) {
                        break error.to_string();
                    }
                    continue;
                }
                // The game has let go of the socket: say goodbye.
                Err(TryRecvError::Disconnected) => {
                    let _ = socket.close(None);
                    let _ = socket.flush();
                    return;
                }
                Err(TryRecvError::Empty) => {}
            }
            match socket.read() {
                Ok(Message::Text(text)) => {
                    if received.send(Incoming::Text(text.to_string())).is_err() {
                        return;
                    }
                }
                Ok(Message::Close(frame)) => break frame.map_or_else(|| "the relay closed the connection".to_string(), |frame| frame.reason.to_string()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    // Nothing came in; send anything still queued.
                    if let Err(error) = socket.flush() {
                        if !matches!(&error, tungstenite::Error::Io(io) if matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)) {
                            break error.to_string();
                        }
                    }
                }
                Err(error) => break error.to_string(),
            }
        };
        let _ = received.send(Incoming::Closed(why));
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Incoming;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::{CloseEvent, Event, MessageEvent, WebSocket};

    pub struct Socket {
        socket: WebSocket,
        state: Rc<RefCell<State>>,
        _handlers: [Closure<dyn FnMut(Event)>; 4],
    }

    #[derive(Default)]
    struct State {
        open: bool,
        /// What was sent before the socket opened, to go when it does.
        waiting: Vec<String>,
        incoming: VecDeque<Incoming>,
    }

    impl Socket {
        /// Starts opening the socket. Messages sent before it opens go once it does.
        pub fn connect(url: &str) -> Result<Self, String> {
            let socket = WebSocket::new(url).map_err(|_| format!("cannot open a connection to {url}"))?;
            let state = Rc::new(RefCell::new(State::default()));
            let on_open = {
                let (state, socket) = (Rc::clone(&state), socket.clone());
                Closure::<dyn FnMut(Event)>::new(move |_: Event| {
                    let mut state = state.borrow_mut();
                    state.open = true;
                    for text in state.waiting.drain(..) {
                        let _ = socket.send_with_str(&text);
                    }
                })
            };
            let on_message = {
                let state = Rc::clone(&state);
                Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                    if let Some(text) = event.dyn_ref::<MessageEvent>().and_then(|event| event.data().as_string()) {
                        state.borrow_mut().incoming.push_back(Incoming::Text(text));
                    }
                })
            };
            let on_close = {
                let state = Rc::clone(&state);
                Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                    let reason = event.dyn_ref::<CloseEvent>().map(CloseEvent::reason).filter(|reason| !reason.is_empty()).unwrap_or_else(|| "the connection closed".to_string());
                    let mut state = state.borrow_mut();
                    state.open = false;
                    state.incoming.push_back(Incoming::Closed(reason));
                })
            };
            let on_error = {
                let state = Rc::clone(&state);
                Closure::<dyn FnMut(Event)>::new(move |_: Event| state.borrow_mut().incoming.push_back(Incoming::Closed("the connection failed".to_string())))
            };
            socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
            socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
            socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
            socket.set_onerror(Some(on_error.as_ref().unchecked_ref()));
            Ok(Self { socket, state, _handlers: [on_open, on_message, on_close, on_error] })
        }

        pub fn send(&self, text: String) {
            let mut state = self.state.borrow_mut();
            if state.open {
                let _ = self.socket.send_with_str(&text);
            } else {
                state.waiting.push(text);
            }
        }

        pub fn poll(&self) -> Vec<Incoming> {
            self.state.borrow_mut().incoming.drain(..).collect()
        }
    }

    impl Drop for Socket {
        fn drop(&mut self) {
            let _ = self.socket.close();
        }
    }
}
