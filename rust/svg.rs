use std::fmt::Write as _;

use crate::ast::DefKind;
use crate::render::{Color32, RenderOptions};
use crate::timeline::{Compiled, ObjectState};

pub fn render(compiled: &Compiled, t_ms: f64, opts: &RenderOptions) -> String {
    let states = compiled.sample(t_ms);
    let mut out = String::with_capacity(16_384);
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#,
        w = opts.width,
        h = opts.height
    );
    if let Some(bg) = opts.background {
        let _ = write!(
            out,
            r#"<rect width="{}" height="{}" fill="{}"/>"#,
            opts.width,
            opts.height,
            css_color(bg)
        );
    }
    let sx = opts.width as f64 / compiled.stage_w.max(1e-9);
    let sy = opts.height as f64 / compiled.stage_h.max(1e-9);
    if (sx - 1.0).abs() > 1e-9 || (sy - 1.0).abs() > 1e-9 {
        let _ = write!(out, r#"<g transform="scale({sx:.6},{sy:.6})">"#);
    }
    let mut roots = compiled.roots.clone();
    roots.sort_by(|&a, &b| {
        states[a]
            .map(|s| s.z_index)
            .unwrap_or(0.0)
            .total_cmp(&states[b].map(|s| s.z_index).unwrap_or(0.0))
            .then(a.cmp(&b))
    });
    for root in roots {
        draw_object(
            &mut out,
            root,
            1.0,
            &states,
            compiled,
            0,
            compiled.stage_w,
            compiled.stage_h,
        );
    }
    if (sx - 1.0).abs() > 1e-9 || (sy - 1.0).abs() > 1e-9 {
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_object(
    out: &mut String,
    idx: usize,
    parent_alpha: f64,
    states: &[Option<ObjectState<'_>>],
    compiled: &Compiled,
    depth: usize,
    stage_w: f64,
    stage_h: f64,
) {
    if depth > 64 {
        return;
    }
    let Some(st) = states.get(idx).and_then(|s| *s) else {
        return;
    };
    let (w, h) = content_size(&st);
    let (bw, bh) = box_size(&st);
    let alpha = (st.alpha * parent_alpha).clamp(0.0, 1.0);
    if alpha <= 0.001 {
        return;
    }
    let rx = if st.transform.x_pct {
        stage_w * st.transform.x / 100.0
    } else {
        st.transform.x
    };
    let ry = if st.transform.y_pct {
        stage_h * st.transform.y / 100.0
    } else {
        st.transform.y
    };
    let transform = format!(
        "translate({rx:.4},{ry:.4}) rotate({rz:.4}) scale({s:.4}) translate({ax:.4},{ay:.4})",
        rz = st.transform.rotate_z,
        s = st.transform.scale,
        ax = -st.base.anchor_x * w,
        ay = -st.base.anchor_y * h
    );
    let _ = write!(out, r#"<g transform="{transform}">"#);
    match st.base.kind {
        DefKind::Text => {
            let family = xml_escape(&format!("{},sans-serif", st.base.font_family));
            let fill = css_color(Color32 {
                r: (st.color.r * 255.0).round() as u8,
                g: (st.color.g * 255.0).round() as u8,
                b: (st.color.b * 255.0).round() as u8,
                a: 255,
            });
            let _ = write!(
                out,
                r#"<text x="0" y="{:.4}" font-family="{family}" font-size="{:.4}" font-weight="{}" fill="{fill}" fill-opacity="{alpha:.4}" xml:space="preserve">{}</text>"#,
                st.font_size * 0.82,
                st.font_size,
                if st.base.bold { "bold" } else { "normal" },
                xml_escape(st.content)
            );
        }
        DefKind::Button => {
            let fill = css_color(Color32 {
                r: (st.base.fill_color.r * 255.0).round() as u8,
                g: (st.base.fill_color.g * 255.0).round() as u8,
                b: (st.base.fill_color.b * 255.0).round() as u8,
                a: 255,
            });
            let tcol = css_color(Color32 {
                r: (st.base.text_color.r * 255.0).round() as u8,
                g: (st.base.text_color.g * 255.0).round() as u8,
                b: (st.base.text_color.b * 255.0).round() as u8,
                a: 255,
            });
            let _ = write!(
                out,
                r#"<rect x="0" y="0" width="{w:.4}" height="{h:.4}" rx="3" fill="{fill}" fill-opacity="{:.4}"/>"#,
                st.base.fill_alpha * alpha
            );
            let _ = write!(
                out,
                r#"<text x="20" y="{:.4}" font-family="{}" font-size="{:.4}" fill="{tcol}" fill-opacity="{:.4}" xml:space="preserve">{}</text>"#,
                st.font_size * 0.82 + 10.0,
                xml_escape(&st.base.font_family),
                st.font_size,
                st.base.text_alpha * alpha,
                xml_escape(&st.content)
            );
        }
        DefKind::Path => {
            let vb = st.base.view_box;
            let sx = w / vb[2].max(1e-9);
            let sy = h / vb[3].max(1e-9);
            let fill = css_color(Color32 {
                r: (st.base.fill_color.r * 255.0).round() as u8,
                g: (st.base.fill_color.g * 255.0).round() as u8,
                b: (st.base.fill_color.b * 255.0).round() as u8,
                a: 255,
            });
            let stroke = css_color(Color32 {
                r: (st.base.border_color.r * 255.0).round() as u8,
                g: (st.base.border_color.g * 255.0).round() as u8,
                b: (st.base.border_color.b * 255.0).round() as u8,
                a: 255,
            });
            let _ = write!(
                out,
                r#"<path d="{}" transform="scale({sx:.6},{sy:.6}) translate({:.4},{:.4})" fill="{fill}" fill-opacity="{:.4}" stroke="{stroke}" stroke-opacity="{:.4}" stroke-width="{:.4}"/>"#,
                xml_escape(&st.base.d),
                -vb[0],
                -vb[1],
                st.base.fill_alpha * alpha,
                st.base.border_alpha * alpha,
                st.base.border_width
            );
        }
    }

    let mut children = compiled.objects[idx].children.clone();
    children.sort_by(|&a, &b| {
        states[a]
            .map(|s| s.z_index)
            .unwrap_or(0.0)
            .total_cmp(&states[b].map(|s| s.z_index).unwrap_or(0.0))
            .then(a.cmp(&b))
    });
    for child in children {
        let Some(cs) = states.get(child).and_then(|s| *s) else {
            continue;
        };
        let (cw, ch) = content_size(&cs);
        let (cbw, cbh) = box_size(&cs);
        let ct = cs.transform;
        let cx = if ct.x_pct { bw * ct.x / 100.0 } else { ct.x };
        let cy = if ct.y_pct { bh * ct.y / 100.0 } else { ct.y };
        let child_transform = format!(
            "translate({cx:.4},{cy:.4}) rotate({:.4}) scale({:.4}) translate({:.4},{:.4})",
            ct.rotate_z,
            ct.scale,
            -cs.base.anchor_x * cw,
            -cs.base.anchor_y * ch
        );
        let _ = write!(out, r#"<g transform="{child_transform}">"#);
        draw_content_only(out, &cs, cw, ch, alpha);
        let _ = write!(out, "</g>");
        // Recurse without re-emitting this child's transform. A small helper
        // would need another parameter; instead inline the child's own
        // children here.
        draw_grandchildren(out, child, alpha, states, compiled, depth + 2, cbw, cbh);
    }
    let _ = write!(out, "</g>");
}

fn draw_grandchildren(
    out: &mut String,
    parent_idx: usize,
    parent_alpha: f64,
    states: &[Option<ObjectState<'_>>],
    compiled: &Compiled,
    depth: usize,
    parent_w: f64,
    parent_h: f64,
) {
    if depth > 64 {
        return;
    }
    let mut children = compiled.objects[parent_idx].children.clone();
    children.sort_by(|&a, &b| {
        states[a]
            .map(|s| s.z_index)
            .unwrap_or(0.0)
            .total_cmp(&states[b].map(|s| s.z_index).unwrap_or(0.0))
            .then(a.cmp(&b))
    });
    for child in children {
        let Some(cs) = states.get(child).and_then(|s| *s) else {
            continue;
        };
        let (cw, ch) = content_size(&cs);
        let (cbw, cbh) = box_size(&cs);
        let ct = cs.transform;
        let cx = if ct.x_pct {
            parent_w * ct.x / 100.0
        } else {
            ct.x
        };
        let cy = if ct.y_pct {
            parent_h * ct.y / 100.0
        } else {
            ct.y
        };
        let t = format!(
            "translate({cx:.4},{cy:.4}) rotate({:.4}) scale({:.4}) translate({:.4},{:.4})",
            ct.rotate_z,
            ct.scale,
            -cs.base.anchor_x * cw,
            -cs.base.anchor_y * ch
        );
        let alpha = (cs.alpha * parent_alpha).clamp(0.0, 1.0);
        if alpha <= 0.001 {
            continue;
        }
        let _ = write!(out, r#"<g transform="{t}">"#);
        draw_content_only(out, &cs, cw, ch, alpha);
        draw_grandchildren(out, child, alpha, states, compiled, depth + 1, cbw, cbh);
        let _ = write!(out, "</g>");
    }
}

fn draw_content_only(out: &mut String, st: &ObjectState<'_>, w: f64, h: f64, alpha: f64) {
    match st.base.kind {
        DefKind::Text => {
            let fill = css_color(Color32 {
                r: (st.color.r * 255.0).round() as u8,
                g: (st.color.g * 255.0).round() as u8,
                b: (st.color.b * 255.0).round() as u8,
                a: 255,
            });
            let _ = write!(
                out,
                r#"<text x="0" y="{:.4}" font-family="{}" font-size="{:.4}" font-weight="{}" fill="{fill}" fill-opacity="{alpha:.4}" xml:space="preserve">{}</text>"#,
                st.font_size * 0.82,
                xml_escape(&st.base.font_family),
                st.font_size,
                if st.base.bold { "bold" } else { "normal" },
                xml_escape(st.content)
            );
        }
        DefKind::Button => {
            let fill = css_color(Color32 {
                r: (st.base.fill_color.r * 255.0).round() as u8,
                g: (st.base.fill_color.g * 255.0).round() as u8,
                b: (st.base.fill_color.b * 255.0).round() as u8,
                a: 255,
            });
            let _ = write!(
                out,
                r#"<rect x="0" y="0" width="{w:.4}" height="{h:.4}" rx="3" fill="{fill}" fill-opacity="{:.4}"/>"#,
                st.base.fill_alpha * alpha
            );
            let tcol = css_color(Color32 {
                r: (st.base.text_color.r * 255.0).round() as u8,
                g: (st.base.text_color.g * 255.0).round() as u8,
                b: (st.base.text_color.b * 255.0).round() as u8,
                a: 255,
            });
            let _ = write!(
                out,
                r##"<text x="20" y="{:.4}" font-family="{}" font-size="{:.4}" fill="{tcol}" fill-opacity="{:.4}" xml:space="preserve">{}</text>"##,
                st.font_size * 0.82 + 10.0,
                xml_escape(&st.base.font_family),
                st.font_size,
                st.base.text_alpha * alpha,
                xml_escape(st.content)
            );
        }
        DefKind::Path => {
            let vb = st.base.view_box;
            let fill = css_color(Color32 {
                r: (st.base.fill_color.r * 255.0).round() as u8,
                g: (st.base.fill_color.g * 255.0).round() as u8,
                b: (st.base.fill_color.b * 255.0).round() as u8,
                a: 255,
            });
            let stroke = css_color(Color32 {
                r: (st.base.border_color.r * 255.0).round() as u8,
                g: (st.base.border_color.g * 255.0).round() as u8,
                b: (st.base.border_color.b * 255.0).round() as u8,
                a: 255,
            });
            let _ = write!(
                out,
                r#"<path d="{}" transform="scale({:.6},{:.6}) translate({:.4},{:.4})" fill="{fill}" fill-opacity="{:.4}" stroke="{stroke}" stroke-opacity="{:.4}" stroke-width="{:.4}"/>"#,
                xml_escape(&st.base.d),
                w / vb[2].max(1e-9),
                h / vb[3].max(1e-9),
                -vb[0],
                -vb[1],
                st.base.fill_alpha * alpha,
                st.base.border_alpha * alpha,
                st.base.border_width
            );
        }
    }
}

fn content_size(st: &ObjectState<'_>) -> (f64, f64) {
    match st.base.kind {
        DefKind::Text | DefKind::Button => {
            let text = st.content;
            let mut max_line = 0.0f64;
            let mut line = 0.0f64;
            for c in text.chars() {
                if c == '\n' {
                    max_line = max_line.max(line);
                    line = 0.0;
                } else {
                    line += glyph_em(c) * st.font_size;
                }
            }
            max_line = max_line.max(line);
            if st.base.kind == DefKind::Button {
                (max_line + 40.0, st.font_size + 20.0)
            } else {
                (max_line, st.font_size)
            }
        }
        DefKind::Path => {
            let vb = st.base.view_box;
            (
                if st.base.width > 0.0 {
                    st.base.width
                } else {
                    vb[2] * st.transform.scale
                },
                if st.base.height > 0.0 {
                    st.base.height
                } else {
                    vb[3] * st.transform.scale
                },
            )
        }
    }
}

fn box_size(st: &ObjectState<'_>) -> (f64, f64) {
    match st.base.kind {
        DefKind::Text => (
            if st.base.width > 0.0 {
                st.base.width
            } else {
                st.font_size
            },
            if st.base.height > 0.0 {
                st.base.height
            } else {
                st.font_size
            },
        ),
        _ => content_size(st),
    }
}

fn glyph_em(c: char) -> f64 {
    if c.is_whitespace() || c == '\u{3000}' {
        if c == ' ' {
            0.3
        } else {
            1.0
        }
    } else if (c as u32) < 0x2E80 {
        0.56
    } else {
        1.0
    }
}

fn css_color(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}
