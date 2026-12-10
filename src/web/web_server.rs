use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
};

use crate::{
    board::movement::{Move, MoveResult}, game::chess::Chess, options::Options,
};

enum RequestType {
    ResourceOk(String),
    ResourceErr,
    UciOk(Move),
    UciErr,
    Sync,
    BotMove,
    Reset,
    Turn,
    UnknownRequest,
}

impl From<io::Result<String>> for RequestType {
    fn from(value: io::Result<String>) -> Self {
        match value {
            Ok(content) => Self::ResourceOk(content),
            Err(_) => Self::ResourceErr,
        }
    }
}

impl From<Result<Move, String>> for RequestType {
    fn from(value: Result<Move, String>) -> Self {
        match value {
            Ok(m) => Self::UciOk(m),
            Err(_) => Self::UciErr,
        }
    }
}

pub struct WebServer<'a> {
    ip: &'a str,
    chess: Chess,
    play_white: bool,
    _white_on_bottom: bool,
    pvp: bool,
}

impl<'a> WebServer<'a> {
    pub fn new(ip: &'a str, options: Options) -> io::Result<Self> {
        Ok(Self {
            ip,
            chess: Chess::new(options.depth, options.thread_count),
            play_white: options.play_white,
            _white_on_bottom: options.force_white_bottom,
            pvp: options.pvp,
        })
    }

    fn status_line(code: u16, message: Option<&str>) -> String {
        if code >= 200 && code < 300 {
            format!("HTTP/1.1 {code} Ok")
        } else if code >= 400 && code < 500 {
            match message {
                Some(message) => format!("HTTP/1.1 {code} {message}"),
                None => format!("HTTP/1.1 {code} Bad Request"),
            }
        } else if code >= 500 && code < 600 {
            format!("HTTP/1.1 {code} Internal Server Error")
        } else {
            unreachable!()
        }
    }

    fn get_request_type(stream: &TcpStream) -> RequestType {
        let mut buf_reader = BufReader::new(stream);
        let mut request_line = String::new();
        let _ = buf_reader.read_line(&mut request_line);

        match request_line.trim() {
            "GET / HTTP/1.1" => fs::read_to_string("src/web/index.html").into(),
            "GET /style.css HTTP/1.1" => fs::read_to_string("src/web/style.css").into(),
            "GET /script.js HTTP/1.1" => fs::read_to_string("src/web/script.js").into(),
            "GET /turn HTTP/1.1" => RequestType::Turn,
            "GET /board HTTP/1.1" => RequestType::Sync,
            "POST /bot_move HTTP/1.1" => RequestType::BotMove,
            "POST /reset HTTP/1.1" => RequestType::Reset,
            "POST /move HTTP/1.1" => {
                let mut content_length = 0;

                loop {
                    let mut line = String::new();
                    buf_reader.read_line(&mut line).unwrap();

                    let line = line.trim_end();

                    if line.is_empty() {
                        break;
                    }

                    if let Some(value) = line.strip_prefix("Content-Length: ") {
                        content_length = value.parse::<usize>().unwrap();
                    }
                }

                let mut body = vec![0u8; content_length];
                buf_reader.read_exact(&mut body).unwrap();
                let body = String::from_utf8_lossy(&body[..]).to_string();
                Move::from_uci(&body).into()
            }
            _ => RequestType::UnknownRequest,
        }
    }

    fn handle_request(
        &mut self,
        stream: &mut TcpStream,
        should_reset: &mut bool,
        bot_turn: &mut bool,
    ) {
        let (status_line, contents) = match Self::get_request_type(&stream) {
            RequestType::ResourceOk(content) => (Self::status_line(200, None), content),
            RequestType::ResourceErr => (Self::status_line(500, None), String::new()),
            RequestType::UciOk(movement) => {
                if *bot_turn && !self.pvp {
                    (
                        Self::status_line(400, Some("Not player move")),
                        String::new(),
                    )
                } else {
                    let move_result = self.chess.make_move(movement);
                    match move_result {
                        MoveResult::CheckMate | MoveResult::Draw => {
                            *should_reset = true;
                        }
                        MoveResult::Ok => {
                            *bot_turn = true;
                        }
                        MoveResult::Illegal => (),
                    }
                    (Self::status_line(200, None), move_result.to_string())
                }
            }
            RequestType::UciErr => (
                Self::status_line(400, Some("Bad UCI format")),
                String::new(),
            ),
            RequestType::UnknownRequest => {
                (Self::status_line(404, Some("Not Found")), String::new())
            }
            RequestType::Sync => {
                let res = (Self::status_line(200, None), self.chess.board().to_net());
                if *should_reset {
                    *bot_turn = !self.play_white;
                    self.chess.reset();
                    *should_reset = false;
                }
                res
            }
            RequestType::BotMove => {
                if !*bot_turn || self.pvp {
                    (Self::status_line(400, Some("Not bot move")), String::new())
                } else {
                    let bot_move = self.chess.search();

                    let move_result = self.chess.make_move(bot_move.0);
                    match move_result {
                        MoveResult::CheckMate | MoveResult::Draw => {
                            *should_reset = true;
                        }
                        _ => (),
                    }
                    *bot_turn = false;
                    (Self::status_line(200, None), move_result.to_string())
                }
            }
            RequestType::Reset => {
                self.chess.reset();
                *bot_turn = !self.play_white;
                (Self::status_line(200, None), String::new())
            }
            RequestType::Turn => {
                if *bot_turn && !self.pvp {
                    (Self::status_line(200, None), String::from("bot"))
                } else {
                    (Self::status_line(200, None), String::from("player"))
                }
            }
        };

        let length = contents.len();
        let response = format!("{status_line}\r\nContent-Length: {length}\r\n\r\n{contents}");

        stream.write_all(response.as_bytes()).unwrap();
    }

    pub fn start(mut self) {
        let mut should_reset = false;
        let mut bot_turn = !self.play_white;
        let listener = TcpListener::bind(self.ip).unwrap();

        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            self.handle_request(&mut stream, &mut should_reset, &mut bot_turn);
        }
    }
}
