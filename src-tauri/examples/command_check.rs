//! Try command mode with the real AI model on a few typical requests.
//!
//!   cargo run --release --example command_check -- <llm.gguf>

use spenmanship_lib::llm::{command, llama::LlamaEngine};
use std::time::{Duration, Instant};

const TEXT: &str = "Hi Sam, I just wanted to let you know that the quarterly report is now finished and I will be \
sending it over to you on Wednesday afternoon, once Priya has had a chance to check the figures. Let me know if \
you need anything else before then.";

const INSTRUCTIONS: [&str; 5] = [
    "make this shorter",
    "turn this into bullet points",
    "translate to Spanish",
    "make it more casual",
    "fix the spelling",
];

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("path to the .gguf model");
    let t = Instant::now();
    let llm = LlamaEngine::load(path.as_ref())?;
    println!("load: {} ms\n\nTEXT: {TEXT}", t.elapsed().as_millis());
    for instruction in INSTRUCTIONS {
        let t = Instant::now();
        let text = if instruction == "fix the spelling" { "Teh meeting is on wendesday at the ofice." } else { TEXT };
        match command::rewrite(&llm, instruction, text, Duration::from_secs(60)) {
            Ok(out) => println!("\n[{instruction}] {} ms\n{out}", t.elapsed().as_millis()),
            Err(e) => println!("\n[{instruction}] FAILED: {e:#}"),
        }
    }
    Ok(())
}
