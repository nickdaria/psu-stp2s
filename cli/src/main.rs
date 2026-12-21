mod args;
mod commands;
mod serial;

fn main() -> anyhow::Result<()> {
    use clap::Parser;
    commands::run(args::Args::parse())
}

#[cfg(test)]
mod tests;
