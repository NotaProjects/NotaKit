use nota_core::{render_svg, RenderOptions};
use std::{
    env, fs,
    io::{self, Read, Write},
    process::ExitCode,
};

const HELP: &str = "用法: nota-svg [--json] [--width PT] [--mode staff|jianpu|mixed|single] [--no-embed-fonts] [文件|-]
从文件或标准输入读取 NotaScript，指定 --json 时读取 NotaScore JSON。SVG 写入标准输出。";

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let mut options = RenderOptions::default();
    let mut json = false;
    let mut file = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--json" => json = true,
            "--no-embed-fonts" => options.embed_fonts = false,
            "--mode" => options = options.with_mode(&args.next().ok_or("缺少谱式")?)?,
            "--width" => {
                options.width = args
                    .next()
                    .ok_or("缺少宽度")?
                    .parse()
                    .map_err(|_| "宽度应为数字")?
            }
            s if s.starts_with('-') && s != "-" => return Err(format!("未知选项 {arg}\n{HELP}")),
            _ if file.is_some() => return Err(HELP.into()),
            _ => file = Some(arg),
        }
    }
    let input = match file.as_deref() {
        None | Some("-") => {
            let mut text = String::new();
            io::stdin()
                .read_to_string(&mut text)
                .map_err(|e| e.to_string())?;
            text
        }
        Some(path) => fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
    };
    let score = if json {
        serde_json::from_str(&input).map_err(|e| format!("NotaScore 数据无效：{e}"))?
    } else {
        nota_script::parse(&input).map_err(|e| e.to_string())?
    };
    let svg = render_svg(&score, options)?;
    io::stdout()
        .write_all(svg.as_bytes())
        .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
