use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use bas_engine::ast::Script;
use bas_engine::render::RenderOptions;
use bas_engine::timeline::Compiled;
use bas_engine::validate::{check_compiled, validate_script, Tier};
use bas_engine::Parser;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bas-rs: error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" || args[0] == "help" {
        print_help();
        return Ok(());
    }
    let cmd = args[0].as_str();
    let rest = &args[1..];
    match cmd {
        "check" => cmd_check(rest),
        "inspect" => cmd_inspect(rest),
        "eval" => cmd_eval(rest),
        "render" => cmd_render(rest),
        "frames" => cmd_frames(rest),
        "bench" => cmd_bench(rest),
        "svg" => cmd_svg(rest),
        other => Err(format!("unknown command `{other}` (try --help)")),
    }
}

fn print_help() {
    println!(
        "bas-rs — native BAS engine

Usage:
  bas-rs check   <file> [--tier modern|safe|legacy] [--json]
  bas-rs inspect <file> [--json]
  bas-rs eval    <file> --at <ms> [--width 960] [--height 540] [--json]
  bas-rs render  <file> --at <ms> --out <png> [--width 960] [--height 540] [--bg 0x000000|none]
  bas-rs frames  <file> --start <ms> --end <ms> --fps <n> --out-dir <dir> [--prefix frame]
  bas-rs bench   <file> [--frames 600] [--fps 60] [--width 960] [--height 540] [--render] [--json]
  bas-rs svg     <file> --at <ms> --out <svg> [--width 960] [--height 540]

Examples:
  bas-rs check data/scenes/s1.bas
  bas-rs render data/scenes/s10.bas --at 3000 --out /tmp/frame.png --width 1920 --height 1080
  bas-rs bench bas-studio/design/astro-fluid/build_fluid2.bas --frames 1200 --render --json
"
    );
}

#[derive(Clone)]
struct Common {
    file: PathBuf,
    width: u32,
    height: u32,
    json: bool,
}

fn common(args: &[String], need_file: bool) -> Result<Common, String> {
    let mut file = None;
    let mut width = 960u32;
    let mut height = 540u32;
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "--width" => {
                i += 1;
                width = args
                    .get(i)
                    .ok_or("--width needs a value")?
                    .parse()
                    .map_err(|_| "bad --width")?;
            }
            "--height" => {
                i += 1;
                height = args
                    .get(i)
                    .ok_or("--height needs a value")?
                    .parse()
                    .map_err(|_| "bad --height")?;
            }
            "--json" => json = true,
            "--tier" | "--at" | "--out" | "--bg" | "--start" | "--end" | "--fps" | "--out-dir"
            | "--prefix" | "--frames" => {
                // option with a value, consumed by the command parser
                i += 1;
            }
            "--render" | "--no-shadow" => {}
            x if x.starts_with('-') => return Err(format!("unknown option `{x}`")),
            x => {
                if file.is_some() {
                    return Err(format!("unexpected argument `{x}`"));
                }
                file = Some(PathBuf::from(x));
            }
        }
        i += 1;
    }
    if need_file && file.is_none() {
        return Err("missing <file>".into());
    }
    Ok(Common {
        file: file.unwrap_or_default(),
        width,
        height,
        json,
    })
}

fn tier_arg(args: &[String]) -> Result<Tier, String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--tier" {
            i += 1;
            let v = args.get(i).ok_or("--tier needs a value")?;
            return Tier::parse(v)
                .ok_or_else(|| format!("unknown tier `{v}` (modern|safe|legacy)"));
        }
        i += 1;
    }
    Ok(Tier::Modern)
}

fn get_opt(args: &[String], key: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == key {
            return args.get(i + 1).cloned();
        }
        i += 1;
    }
    None
}

fn has_flag(args: &[String], key: &str) -> bool {
    args.iter().any(|a| a == key)
}

fn read_parse(path: &Path) -> Result<(String, Script), String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let script = Parser::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((text, script))
}

fn compile(script: &Script, width: u32, height: u32) -> Result<Compiled, String> {
    bas_engine::timeline::compile(script, width as f64, height as f64)
        .map_err(|e| format!("compile error: {e}"))
}

fn cmd_check(args: &[String]) -> Result<(), String> {
    let c = common(args, true)?;
    let tier = tier_arg(args)?;
    let (_text, script) = read_parse(&c.file)?;
    let structural = validate_script(&script);
    if !structural.is_empty() {
        if c.json {
            println!(
                "{{\"ok\":false,\"errors\":{},\"warnings\":[],\"stats\":null}}",
                json_array(&structural)
            );
        } else {
            for e in &structural {
                eprintln!("ERROR {e}");
            }
        }
        return Err("structural validation failed".into());
    }
    let comp = compile(&script, c.width, c.height)?;
    let report = check_compiled(&comp, tier);
    if c.json {
        println!(
            "{{\"ok\":{},\"tier\":\"{}\",\"errors\":{},\"warnings\":{},\"stats\":{}}}",
            report.ok(),
            tier_name(tier),
            json_array(&report.errors),
            json_array(&report.warnings),
            stats_json(&report.stats)
        );
    } else {
        for e in &report.errors {
            eprintln!("ERROR {e}");
        }
        for w in &report.warnings {
            eprintln!("WARN  {w}");
        }
        println!(
            "{}  {}  objects={} chains={} segments={} bytes={} duration={:.0}ms keyframes={}",
            if report.ok() { "OK" } else { "FAIL" },
            c.file.display(),
            report.stats.objects,
            report.stats.chains,
            report.stats.segments,
            report.stats.bytes,
            report.stats.duration_ms,
            report.stats.keyframes
        );
    }
    if report.ok() {
        Ok(())
    } else {
        Err("budget validation failed".into())
    }
}

fn cmd_inspect(args: &[String]) -> Result<(), String> {
    let c = common(args, true)?;
    let (_text, script) = read_parse(&c.file)?;
    let comp = compile(&script, c.width, c.height)?;
    if c.json {
        print!(
            "{{\"file\":{},\"stats\":{},\"objects\":[",
            json_str(&c.file.to_string_lossy()),
            stats_json(&comp.stats)
        );
        for (i, o) in comp.objects.iter().enumerate() {
            if i != 0 {
                print!(",");
            }
            print!(
                "{{\"name\":{},\"kind\":\"{}\",\"parent\":{},\"lifetimeMs\":{:.3},\"chainMs\":{:.3},\"tfSegments\":{},\"alphaSegments\":{},\"colorSegments\":{},\"contentEvents\":{}}}",
                json_str(&o.name),
                o.base.kind.as_str(),
                o.parent.map(|p| json_str(&comp.objects[p].name)).unwrap_or_else(|| "null".into()),
                o.lifetime_ms,
                o.chain_ms,
                o.tf.len(),
                o.alpha.len(),
                o.color.len(),
                o.content_events.len()
            );
        }
        println!("]}}");
    } else {
        println!(
            "{}  {} objects / {} chains / {} segments / {} bytes / {:.0} ms / {} keyframes",
            c.file.display(),
            comp.stats.objects,
            comp.stats.chains,
            comp.stats.segments,
            comp.stats.bytes,
            comp.stats.duration_ms,
            comp.stats.keyframes
        );
        for o in &comp.objects {
            println!(
                "  {:<12} {:<6} parent={:<10} life={:>7.0}ms tf={:<3} alpha={:<3} color={:<3} content={}",
                o.name,
                o.base.kind.as_str(),
                o.parent.map(|p| comp.objects[p].name.as_str()).unwrap_or("-"),
                o.lifetime_ms,
                o.tf.len(),
                o.alpha.len(),
                o.color.len(),
                o.content_events.len()
            );
        }
    }
    Ok(())
}

fn cmd_eval(args: &[String]) -> Result<(), String> {
    let c = common(args, true)?;
    let at: f64 = get_opt(args, "--at")
        .ok_or("missing --at <ms>")?
        .parse()
        .map_err(|_| "bad --at")?;
    let (_text, script) = read_parse(&c.file)?;
    let comp = compile(&script, c.width, c.height)?;
    let states = comp.sample(at);
    if c.json {
        print!(
            "{{\"at\":{at},\"width\":{},\"height\":{},\"objects\":[",
            c.width, c.height
        );
        let mut first = true;
        for s in states.iter().flatten() {
            if !first {
                print!(",");
            }
            first = false;
            print!(
                "{{\"name\":{},\"kind\":\"{}\",\"x\":{:.4},\"xPct\":{},\"xPx\":{:.4},\"y\":{:.4},\"yPct\":{},\"yPx\":{:.4},\"rotateZ\":{:.4},\"scale\":{:.4},\"alpha\":{:.4},\"color\":\"#{:06x}\",\"fontSize\":{:.4},\"zIndex\":{:.4},\"content\":{}}}",
                json_str(s.name),
                s.base.kind.as_str(),
                s.transform.x,
                s.transform.x_pct,
                if s.transform.x_pct { c.width as f64 * s.transform.x / 100.0 } else { s.transform.x },
                s.transform.y,
                s.transform.y_pct,
                if s.transform.y_pct { c.height as f64 * s.transform.y / 100.0 } else { s.transform.y },
                s.transform.rotate_z,
                s.transform.scale,
                s.alpha,
                s.color.to_u32(),
                s.font_size,
                s.z_index,
                json_str(s.content)
            );
        }
        println!("]}}");
    } else {
        let visible: Vec<_> = states.iter().flatten().collect();
        println!(
            "{}  t={at:.0}ms  visible={}",
            c.file.display(),
            visible.len()
        );
        for s in visible {
            println!(
                "  {:<12} {:<6} x={:>8.2}{} y={:>8.2}{} rz={:>7.2} alpha={:>5.2} size={:>6.2} content={:?}",
                s.name,
                s.base.kind.as_str(),
                s.transform.x,
                if s.transform.x_pct { "%" } else { "px" },
                s.transform.y,
                if s.transform.y_pct { "%" } else { "px" },
                s.transform.rotate_z,
                s.alpha,
                s.font_size,
                s.content
            );
        }
    }
    Ok(())
}

fn parse_bg(s: Option<String>) -> Result<Option<bas_engine::render::Color32>, String> {
    let Some(s) = s else {
        return Ok(Some(bas_engine::render::Color32::BLACK));
    };
    if s == "none" || s == "transparent" {
        return Ok(None);
    }
    let s = s.trim_start_matches("0x").trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).map_err(|_| "bad --bg color")?;
    Ok(Some(bas_engine::render::Color32 {
        r: ((v >> 16) & 0xff) as u8,
        g: ((v >> 8) & 0xff) as u8,
        b: (v & 0xff) as u8,
        a: 255,
    }))
}

fn render_options(c: &Common, args: &[String]) -> Result<RenderOptions, String> {
    Ok(RenderOptions {
        width: c.width,
        height: c.height,
        background: parse_bg(get_opt(args, "--bg"))?,
        text_shadow: !has_flag(args, "--no-shadow"),
    })
}

#[allow(unused_variables)]
fn cmd_render(args: &[String]) -> Result<(), String> {
    let c = common(args, true)?;
    let at: f64 = get_opt(args, "--at")
        .ok_or("missing --at <ms>")?
        .parse()
        .map_err(|_| "bad --at")?;
    let out = get_opt(args, "--out").ok_or("missing --out <png>")?;
    let opts = render_options(&c, args)?;
    let (_text, script) = read_parse(&c.file)?;
    let comp = compile(&script, c.width, c.height)?;
    #[cfg(feature = "cairo")]
    {
        let mut r = bas_engine::render::CairoRenderer::new(opts.width, opts.height)
            .map_err(|e| e.to_string())?;
        let stats = r.draw(&comp, at, &opts).map_err(|e| e.to_string())?;
        r.save_png(&out).map_err(|e| e.to_string())?;
        println!(
            "{} -> {}  t={at:.0}ms  text={} paths={}",
            c.file.display(),
            out,
            stats.text_runs,
            stats.paths
        );
        Ok(())
    }
    #[cfg(not(feature = "cairo"))]
    {
        let _ = (opts, at, out);
        Err("this build was compiled without the `cairo` feature; use `svg` instead".into())
    }
}

fn cmd_svg(args: &[String]) -> Result<(), String> {
    let c = common(args, true)?;
    let at: f64 = get_opt(args, "--at")
        .ok_or("missing --at <ms>")?
        .parse()
        .map_err(|_| "bad --at")?;
    let out = get_opt(args, "--out").ok_or("missing --out <svg>")?;
    let opts = render_options(&c, args)?;
    let (_text, script) = read_parse(&c.file)?;
    let comp = compile(&script, c.width, c.height)?;
    let svg = bas_engine::render::render_svg(&comp, at, &opts);
    fs::write(&out, svg).map_err(|e| format!("cannot write {out}: {e}"))?;
    println!("{} -> {}  t={at:.0}ms", c.file.display(), out);
    Ok(())
}

#[allow(unused_variables)]
fn cmd_frames(args: &[String]) -> Result<(), String> {
    let c = common(args, true)?;
    let start: f64 = get_opt(args, "--start")
        .ok_or("missing --start")?
        .parse()
        .map_err(|_| "bad --start")?;
    let end: f64 = get_opt(args, "--end")
        .ok_or("missing --end")?
        .parse()
        .map_err(|_| "bad --end")?;
    let fps: f64 = get_opt(args, "--fps")
        .unwrap_or_else(|| "60".into())
        .parse()
        .map_err(|_| "bad --fps")?;
    let out_dir = get_opt(args, "--out-dir").ok_or("missing --out-dir")?;
    let prefix = get_opt(args, "--prefix").unwrap_or_else(|| "frame".into());
    if fps <= 0.0 || end < start {
        return Err("bad frame range".into());
    }
    fs::create_dir_all(&out_dir).map_err(|e| format!("cannot create {out_dir}: {e}"))?;
    let (_text, script) = read_parse(&c.file)?;
    let comp = compile(&script, c.width, c.height)?;
    let opts = render_options(&c, args)?;
    let count = (((end - start) * fps / 1000.0).floor() as usize).max(1);
    #[cfg(feature = "cairo")]
    {
        let mut r = bas_engine::render::CairoRenderer::new(opts.width, opts.height)
            .map_err(|e| e.to_string())?;
        let begin = Instant::now();
        for i in 0..count {
            let t = start + (i as f64) * 1000.0 / fps;
            r.draw(&comp, t, &opts).map_err(|e| e.to_string())?;
            let path = Path::new(&out_dir).join(format!("{prefix}_{i:05}.png"));
            r.save_png(&path).map_err(|e| e.to_string())?;
        }
        println!(
            "{} frames -> {} ({:.1} fps, {:.1} ms/frame)",
            count,
            out_dir,
            count as f64 / begin.elapsed().as_secs_f64(),
            begin.elapsed().as_secs_f64() * 1000.0 / count as f64
        );
        Ok(())
    }
    #[cfg(not(feature = "cairo"))]
    {
        let _ = (count, out_dir, prefix, opts);
        Err("this build was compiled without the `cairo` feature".into())
    }
}

#[allow(unused_mut)]
fn cmd_bench(args: &[String]) -> Result<(), String> {
    let c = common(args, true)?;
    let frames: usize = get_opt(args, "--frames")
        .unwrap_or_else(|| "600".into())
        .parse()
        .map_err(|_| "bad --frames")?;
    let fps: f64 = get_opt(args, "--fps")
        .unwrap_or_else(|| "60".into())
        .parse()
        .map_err(|_| "bad --fps")?;
    let do_render = has_flag(args, "--render");
    let text = fs::read_to_string(&c.file)
        .map_err(|e| format!("cannot read {}: {e}", c.file.display()))?;

    let t0 = Instant::now();
    let script = Parser::parse(&text).map_err(|e| e.to_string())?;
    let parse_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let comp = compile(&script, c.width, c.height)?;
    let compile_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let mut states = Vec::with_capacity(comp.objects.len());
    let t2 = Instant::now();
    for i in 0..frames {
        let t = (i as f64) * 1000.0 / fps;
        comp.sample_into(t, &mut states);
    }
    let sample_ms = t2.elapsed().as_secs_f64() * 1000.0;

    let mut render_ms = 0.0;
    let mut drawn = 0usize;
    #[cfg(feature = "cairo")]
    if do_render {
        let opts = RenderOptions {
            width: c.width,
            height: c.height,
            background: Some(bas_engine::render::Color32::BLACK),
            text_shadow: false,
        };
        let mut r = bas_engine::render::CairoRenderer::new(opts.width, opts.height)
            .map_err(|e| e.to_string())?;
        // Warm up Pango layouts and Cairo paths.
        for i in 0..2 {
            let _ = r
                .draw(&comp, (i as f64) * 1000.0 / fps, &opts)
                .map_err(|e| e.to_string())?;
        }
        let t3 = Instant::now();
        for i in 0..frames {
            let t = (i as f64) * 1000.0 / fps;
            let st = r.draw(&comp, t, &opts).map_err(|e| e.to_string())?;
            drawn += st.text_runs + st.paths;
        }
        render_ms = t3.elapsed().as_secs_f64() * 1000.0;
    }
    #[cfg(not(feature = "cairo"))]
    if do_render {
        return Err("this build was compiled without the `cairo` feature".into());
    }

    let total_objects = frames.saturating_mul(comp.objects.len());
    let eval_mobj_s = if sample_ms > 0.0 {
        total_objects as f64 / sample_ms / 1000.0
    } else {
        0.0
    };
    if c.json {
        println!(
            "{{\"file\":{},\"bytes\":{},\"objects\":{},\"chains\":{},\"segments\":{},\"frames\":{},\"parseMs\":{:.3},\"compileMs\":{:.3},\"sampleMs\":{:.3},\"renderMs\":{:.3},\"evalMobjPerSec\":{:.2},\"renderFps\":{:.2},\"drawn\":{}}}",
            json_str(&c.file.to_string_lossy()),
            comp.stats.bytes,
            comp.stats.objects,
            comp.stats.chains,
            comp.stats.segments,
            frames,
            parse_ms,
            compile_ms,
            sample_ms,
            render_ms,
            eval_mobj_s,
            if render_ms > 0.0 { frames as f64 / (render_ms / 1000.0) } else { 0.0 },
            drawn
        );
    } else {
        println!("{}", c.file.display());
        println!(
            "  bytes={} objects={} chains={} segments={}",
            comp.stats.bytes, comp.stats.objects, comp.stats.chains, comp.stats.segments
        );
        println!("  parse={parse_ms:.3}ms compile={compile_ms:.3}ms sample={sample_ms:.3}ms for {frames} frames");
        println!(
            "  eval={eval_mobj_s:.2} Mobject/s ({:.1} frames/s)",
            if sample_ms > 0.0 {
                frames as f64 / (sample_ms / 1000.0)
            } else {
                0.0
            }
        );
        if do_render {
            println!(
                "  render={render_ms:.3}ms ({:.1} fps, {} draws)",
                if render_ms > 0.0 {
                    frames as f64 / (render_ms / 1000.0)
                } else {
                    0.0
                },
                drawn
            );
        }
    }
    Ok(())
}

fn tier_name(t: Tier) -> &'static str {
    match t {
        Tier::Legacy => "legacy",
        Tier::Safe => "safe",
        Tier::Modern => "modern",
    }
}

fn stats_json(s: &bas_engine::Stats) -> String {
    format!(
        "{{\"objects\":{},\"chains\":{},\"segments\":{},\"bytes\":{},\"durationMs\":{:.3},\"keyframes\":{}}}",
        s.objects, s.chains, s.segments, s.bytes, s.duration_ms, s.keyframes
    )
}

fn json_array(items: &[String]) -> String {
    let mut out = String::from("[");
    for (i, s) in items.iter().enumerate() {
        if i != 0 {
            out.push(',');
        }
        out.push_str(&json_str(s));
    }
    out.push(']');
    out
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
