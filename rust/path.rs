//! Small dependency-free SVG path parser used by the native and SVG renderers.
//! It supports M/L/H/V/C/S/Q/T/A/Z and converts elliptical arcs to line
//! segments, which keeps the renderer predictable across Cairo versions.

#[derive(Clone, Debug, PartialEq)]
pub enum PathCmd {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    CurveTo(f64, f64, f64, f64, f64, f64),
    Close,
}

pub fn parse_path(d: &str) -> Result<Vec<PathCmd>, String> {
    let mut p = PathParser { s: d, i: 0 };
    let mut out = Vec::new();
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut sx = 0.0;
    let mut sy = 0.0;
    let mut last_cmd = ' ';
    let mut last_ctrl: Option<(f64, f64)> = None;

    while let Some(cmd) = p.next_command()? {
        let rel = cmd.is_ascii_lowercase();
        let c = cmd.to_ascii_uppercase();
        match c {
            'M' => {
                let mut first = true;
                while p.has_number() {
                    let x = p.number()?;
                    let y = p.number()?;
                    let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                    if first {
                        out.push(PathCmd::MoveTo(x, y));
                        sx = x;
                        sy = y;
                        first = false;
                    } else {
                        out.push(PathCmd::LineTo(x, y));
                    }
                    cx = x;
                    cy = y;
                }
                last_ctrl = None;
            }
            'L' => {
                while p.has_number() {
                    let x = p.number()?;
                    let y = p.number()?;
                    let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                    out.push(PathCmd::LineTo(x, y));
                    cx = x;
                    cy = y;
                }
                last_ctrl = None;
            }
            'H' => {
                while p.has_number() {
                    let x = p.number()?;
                    let x = if rel { cx + x } else { x };
                    out.push(PathCmd::LineTo(x, cy));
                    cx = x;
                }
                last_ctrl = None;
            }
            'V' => {
                while p.has_number() {
                    let y = p.number()?;
                    let y = if rel { cy + y } else { y };
                    out.push(PathCmd::LineTo(cx, y));
                    cy = y;
                }
                last_ctrl = None;
            }
            'C' => {
                while p.has_number() {
                    let x1 = p.number()?;
                    let y1 = p.number()?;
                    let x2 = p.number()?;
                    let y2 = p.number()?;
                    let x = p.number()?;
                    let y = p.number()?;
                    let (x1, y1) = if rel { (cx + x1, cy + y1) } else { (x1, y1) };
                    let (x2, y2) = if rel { (cx + x2, cy + y2) } else { (x2, y2) };
                    let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                    out.push(PathCmd::CurveTo(x1, y1, x2, y2, x, y));
                    last_ctrl = Some((x2, y2));
                    cx = x;
                    cy = y;
                }
            }
            'S' => {
                while p.has_number() {
                    let (x1, y1) = if last_cmd == 'C' || last_cmd == 'S' {
                        let (px, py) = last_ctrl.unwrap_or((cx, cy));
                        (2.0 * cx - px, 2.0 * cy - py)
                    } else {
                        (cx, cy)
                    };
                    let x2 = p.number()?;
                    let y2 = p.number()?;
                    let x = p.number()?;
                    let y = p.number()?;
                    let (x2, y2) = if rel { (cx + x2, cy + y2) } else { (x2, y2) };
                    let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                    out.push(PathCmd::CurveTo(x1, y1, x2, y2, x, y));
                    last_ctrl = Some((x2, y2));
                    cx = x;
                    cy = y;
                    last_cmd = 'S';
                }
            }
            'Q' => {
                while p.has_number() {
                    let x1 = p.number()?;
                    let y1 = p.number()?;
                    let x = p.number()?;
                    let y = p.number()?;
                    let (x1, y1) = if rel { (cx + x1, cy + y1) } else { (x1, y1) };
                    let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                    let c1 = (cx + 2.0 / 3.0 * (x1 - cx), cy + 2.0 / 3.0 * (y1 - cy));
                    let c2 = (x + 2.0 / 3.0 * (x1 - x), y + 2.0 / 3.0 * (y1 - y));
                    out.push(PathCmd::CurveTo(c1.0, c1.1, c2.0, c2.1, x, y));
                    last_ctrl = Some((x1, y1));
                    cx = x;
                    cy = y;
                    last_cmd = 'Q';
                }
            }
            'T' => {
                while p.has_number() {
                    let (x1, y1) = if last_cmd == 'Q' || last_cmd == 'T' {
                        let (px, py) = last_ctrl.unwrap_or((cx, cy));
                        (2.0 * cx - px, 2.0 * cy - py)
                    } else {
                        (cx, cy)
                    };
                    let x = p.number()?;
                    let y = p.number()?;
                    let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                    let c1 = (cx + 2.0 / 3.0 * (x1 - cx), cy + 2.0 / 3.0 * (y1 - cy));
                    let c2 = (x + 2.0 / 3.0 * (x1 - x), y + 2.0 / 3.0 * (y1 - y));
                    out.push(PathCmd::CurveTo(c1.0, c1.1, c2.0, c2.1, x, y));
                    last_ctrl = Some((x1, y1));
                    cx = x;
                    cy = y;
                    last_cmd = 'T';
                }
            }
            'A' => {
                while p.has_number() {
                    let rx = p.number()?;
                    let ry = p.number()?;
                    let rot = p.number()?;
                    let large = p.number()? != 0.0;
                    let sweep = p.number()? != 0.0;
                    let x = p.number()?;
                    let y = p.number()?;
                    let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                    arc_to_lines(&mut out, cx, cy, rx, ry, rot, large, sweep, x, y);
                    cx = x;
                    cy = y;
                }
                last_ctrl = None;
            }
            'Z' => {
                out.push(PathCmd::Close);
                cx = sx;
                cy = sy;
                last_ctrl = None;
            }
            _ => return Err(format!("unsupported SVG path command `{cmd}`")),
        }
        if c != 'S' && c != 'Q' && c != 'T' {
            last_cmd = c;
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn arc_to_lines(
    out: &mut Vec<PathCmd>,
    x1: f64,
    y1: f64,
    rx: f64,
    ry: f64,
    rot_deg: f64,
    large: bool,
    sweep: bool,
    x2: f64,
    y2: f64,
) {
    let mut rx = rx.abs();
    let mut ry = ry.abs();
    if rx < 1e-12 || ry < 1e-12 {
        out.push(PathCmd::LineTo(x2, y2));
        return;
    }
    let phi = rot_deg.to_radians();
    let cosphi = phi.cos();
    let sinphi = phi.sin();
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let x1p = cosphi * dx + sinphi * dy;
    let y1p = -sinphi * dx + cosphi * dy;

    let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let denom = rx2 * y1p2 + ry2 * x1p2;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let sign = if large != sweep { 1.0 } else { -1.0 };
    let coef = if denom <= 0.0 {
        0.0
    } else {
        sign * (num / denom).sqrt()
    };
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cosphi * cxp - sinphi * cyp + (x1 + x2) / 2.0;
    let cy = sinphi * cxp + cosphi * cyp + (y1 + y2) / 2.0;

    let theta1 = f64::atan2((y1p - cyp) / ry, (x1p - cxp) / rx);
    let theta2 = f64::atan2((-y1p - cyp) / ry, (-x1p - cxp) / rx);
    let mut delta = theta2 - theta1;
    if !sweep && delta > 0.0 {
        delta -= std::f64::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f64::consts::TAU;
    }
    let steps = ((delta.abs() / (std::f64::consts::PI / 32.0)).ceil() as usize).clamp(2, 512);
    for i in 1..=steps {
        let th = theta1 + delta * (i as f64 / steps as f64);
        let x = cx + cosphi * rx * th.cos() - sinphi * ry * th.sin();
        let y = cy + sinphi * rx * th.cos() + cosphi * ry * th.sin();
        if i == steps {
            out.push(PathCmd::LineTo(x2, y2));
        } else {
            out.push(PathCmd::LineTo(x, y));
        }
    }
}

struct PathParser<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> PathParser<'a> {
    fn skip(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() || c == ',' {
                self.i += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.s[self.i..].chars().next()
    }

    fn next_command(&mut self) -> Result<Option<char>, String> {
        self.skip();
        let Some(c) = self.peek() else {
            return Ok(None);
        };
        if c.is_ascii_alphabetic() {
            self.i += c.len_utf8();
            Ok(Some(c))
        } else if c.is_ascii_digit() || c == '-' || c == '+' || c == '.' {
            // Implicit command repetition is handled by the caller, but a
            // command at the top level must be explicit.
            Err("expected SVG path command".into())
        } else {
            Err(format!("unexpected character `{c}` in SVG path"))
        }
    }

    fn has_number(&mut self) -> bool {
        self.skip();
        matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '-' || c == '+' || c == '.')
    }

    fn number(&mut self) -> Result<f64, String> {
        self.skip();
        let start = self.i;
        if matches!(self.peek(), Some('+') | Some('-')) {
            self.i += 1;
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.i += 1;
        }
        if self.peek() == Some('.') {
            self.i += 1;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            self.i += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.i += 1;
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        let text = &self.s[start..self.i];
        text.parse::<f64>()
            .map_err(|_| format!("bad SVG path number `{text}`"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_circle_path() {
        let p = parse_path("M50 6 A44 44 0 1 1 49.9 6 Z M50 18 A32 32 0 1 0 50.1 18 Z").unwrap();
        assert!(p.len() > 100);
        assert_eq!(p[0], PathCmd::MoveTo(50.0, 6.0));
        assert!(p.contains(&PathCmd::Close));
    }

    #[test]
    fn parses_relative_curves() {
        let p = parse_path("M0 0 l10 0 c1 2 3 4 5 6 z").unwrap();
        assert_eq!(p[0], PathCmd::MoveTo(0.0, 0.0));
        assert_eq!(p[1], PathCmd::LineTo(10.0, 0.0));
        assert_eq!(p[2], PathCmd::CurveTo(11.0, 2.0, 13.0, 4.0, 15.0, 6.0));
    }
}
