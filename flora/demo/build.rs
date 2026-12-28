fn main() -> Result<(), Box<dyn std::error::Error>> {
    bloom_sdk_build::grammar("grammar.js", "functions.json")
}
