//! Parser for SVG path data: the frame's frog, wordmark and stripes are drawn from the same strings
//! as the mockups. Supports M L H V C Q A Z, absolute and relative.

pub type P = (f32, f32);

/// One segment with absolute coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    Move(P),
    Line(P),
    Quad {
        ctrl: P,
        to: P,
    },
    Cubic {
        c1: P,
        c2: P,
        to: P,
    },
    Arc {
        radii: P,
        rotation: f32,
        large: bool,
        sweep: bool,
        to: P,
    },
    Close,
}

impl Seg {
    /// The segment with `f` applied to every point (radii and flags stay).
    pub fn map(self, f: impl Fn(P) -> P) -> Seg {
        match self {
            Seg::Move(p) => Seg::Move(f(p)),
            Seg::Line(p) => Seg::Line(f(p)),
            Seg::Quad { ctrl, to } => Seg::Quad {
                ctrl: f(ctrl),
                to: f(to),
            },
            Seg::Cubic { c1, c2, to } => Seg::Cubic {
                c1: f(c1),
                c2: f(c2),
                to: f(to),
            },
            Seg::Arc {
                radii,
                rotation,
                large,
                sweep,
                to,
            } => Seg::Arc {
                radii,
                rotation,
                large,
                sweep,
                to: f(to),
            },
            Seg::Close => Seg::Close,
        }
    }
}

enum Token {
    Cmd(char),
    Num(f32),
}

fn tokens(d: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let b = d.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_alphabetic() {
            out.push(Token::Cmd(c));
            i += 1;
        } else if c.is_ascii_digit() || c == '-' || c == '+' || c == '.' {
            let start = i;
            let mut dot = c == '.';
            let mut exp = false;
            i += 1;
            while i < b.len() {
                match b[i] {
                    b'0'..=b'9' => {}
                    b'.' if !dot && !exp => dot = true,
                    b'e' | b'E' if !exp => exp = true,
                    b'-' | b'+' if matches!(b[i - 1], b'e' | b'E') => {}
                    _ => break,
                }
                i += 1;
            }
            if let Ok(n) = d[start..i].parse() {
                out.push(Token::Num(n));
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Parse path data. Stops at the first thing it cannot read.
pub fn parse(d: &str) -> Vec<Seg> {
    let tokens = tokens(d);
    let mut it = tokens.into_iter().peekable();
    let mut out = Vec::new();
    let (mut at, mut start): (P, P) = ((0., 0.), (0., 0.));
    let mut cmd = ' ';
    loop {
        match it.peek() {
            None => return out,
            Some(Token::Cmd(c)) => {
                cmd = *c;
                it.next();
            }
            // Numbers repeat the last command; after a move they are lines.
            Some(Token::Num(_)) => match cmd {
                'M' => cmd = 'L',
                'm' => cmd = 'l',
                'Z' | 'z' | ' ' => return out,
                _ => {}
            },
        }
        let relative = cmd.is_ascii_lowercase();
        let count = match cmd.to_ascii_uppercase() {
            'M' | 'L' => 2,
            'H' | 'V' => 1,
            'C' => 6,
            'Q' => 4,
            'A' => 7,
            'Z' => 0,
            _ => return out,
        };
        let mut n = [0f32; 7];
        for slot in n.iter_mut().take(count) {
            match it.next() {
                Some(Token::Num(v)) => *slot = v,
                _ => return out,
            }
        }
        let origin = if relative { at } else { (0., 0.) };
        let point = |i: usize| (origin.0 + n[i], origin.1 + n[i + 1]);
        let seg = match cmd.to_ascii_uppercase() {
            'M' => Seg::Move(point(0)),
            'L' => Seg::Line(point(0)),
            'H' => Seg::Line((origin.0 + n[0], at.1)),
            'V' => Seg::Line((at.0, origin.1 + n[0])),
            'C' => Seg::Cubic {
                c1: point(0),
                c2: point(2),
                to: point(4),
            },
            'Q' => Seg::Quad {
                ctrl: point(0),
                to: point(2),
            },
            'A' => Seg::Arc {
                radii: (n[0], n[1]),
                rotation: n[2],
                large: n[3] != 0.,
                sweep: n[4] != 0.,
                to: point(5),
            },
            _ => Seg::Close,
        };
        at = match seg {
            Seg::Move(p) | Seg::Line(p) => p,
            Seg::Quad { to, .. } | Seg::Cubic { to, .. } | Seg::Arc { to, .. } => to,
            Seg::Close => start,
        };
        if let Seg::Move(p) = seg {
            start = p;
        }
        out.push(seg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_relative_and_repeated_commands() {
        assert_eq!(
            parse("M10 20h5v-5H1V2l1,1 2 2z"),
            [
                Seg::Move((10., 20.)),
                Seg::Line((15., 20.)),
                Seg::Line((15., 15.)),
                Seg::Line((1., 15.)),
                Seg::Line((1., 2.)),
                Seg::Line((2., 3.)),
                Seg::Line((4., 5.)),
                Seg::Close,
            ]
        );
        assert_eq!(parse("m1 1 1 1"), [Seg::Move((1., 1.)), Seg::Line((2., 2.))]);
    }

    #[test]
    fn curves_and_arcs_are_relative_to_the_start_of_the_segment() {
        assert_eq!(
            parse("M10 10c0-1 2-2 3-3q1 1 2 0a5 5 0 0 1 5 5"),
            [
                Seg::Move((10., 10.)),
                Seg::Cubic {
                    c1: (10., 9.),
                    c2: (12., 8.),
                    to: (13., 7.)
                },
                Seg::Quad {
                    ctrl: (14., 8.),
                    to: (15., 7.)
                },
                Seg::Arc {
                    radii: (5., 5.),
                    rotation: 0.,
                    large: false,
                    sweep: true,
                    to: (20., 12.)
                },
            ]
        );
    }

    #[test]
    fn close_returns_to_the_subpath_start() {
        assert_eq!(parse("M1 1h4zv2").last(), Some(&Seg::Line((1., 3.))));
    }
}
