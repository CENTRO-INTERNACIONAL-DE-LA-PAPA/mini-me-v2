//! `cargo run --features eval-loader --bin load_eval -- <promptfoo output .json>`: loads a
//! recorded evaluation into Mini-Me Canary as a new Project (docs/development.md).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match mini_me_lib::eval_loader::run(&args) {
        Ok(loaded) => {
            for note in &loaded.notes {
                eprintln!("note: {note}");
            }
            println!(
                "Loaded {} Conversations into the Project \"{}\" ({}). Reopen the Projects list \
                 in Mini-Me Canary to see it.",
                loaded.conversations,
                loaded.project.name,
                loaded.project.folder.display()
            );
        }
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    }
}
