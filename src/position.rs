use core::fmt;

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

impl Position {
    #[allow(dead_code)]
    pub fn new(line: usize, start: usize, end: usize) -> Self {
        Position { line, start, end }
    }

    pub fn from(start: Position, end: Position) -> Position {
        Position {
            line: start.line,
            start: start.start,
            end: end.end,
        }
    }

    pub fn advance(&mut self, c: Option<char>) {
        match c {
            Some('\n') => self.advance_line(),
            Some(_) => {
                self.advance_start();
                self.advance_end();
            }
            _ => {}
        }
    }

    fn advance_start(&mut self) {
        self.start += 1;
    }

    fn advance_end(&mut self) {
        self.end += 1;
    }

    fn advance_line(&mut self) {
        self.start = 0;
        self.end = 0;
        self.line += 1;
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{:02}-{:02}", self.line, self.start, self.end)
        // if self.start == self.end {
        //     write!(f, "{}:{}", self.line, self.start)
        // } else {
        //     write!(f, "{}:{}-{}", self.line, self.start, self.end)
        // }
    }
}
