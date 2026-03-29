#[derive(PartialEq)]
pub enum Base {
    Bin,
    Oct,
    Dec,
    Hex,
}

impl Base {
    pub fn valid_digit(&self, d: char) -> bool {
        d.is_digit(self.radix())
    }

    pub fn value(&self, d: char) -> i64 {
        match self {
            Base::Bin | Base::Oct | Base::Dec | Base::Hex if d.is_ascii_digit() => {
                d as i64 - '0' as i64
            }
            Base::Hex if d.is_alphabetic() => d as i64 - 'a' as i64 + 10,
            _ => 0,
        }
    }

    pub fn radix(&self) -> u32 {
        match self {
            Base::Bin => 2,
            Base::Oct => 8,
            Base::Dec => 10,
            Base::Hex => 16,
        }
    }
}
