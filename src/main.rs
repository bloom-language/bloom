fn main() -> anyhow::Result<std::process::ExitCode> {
    bloom::main(std::env::args_os())
}
