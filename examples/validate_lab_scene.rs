//! Validate a captured lab completion without another paid API request.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("Pass the captured bridge JSON path")?;
    let raw = std::fs::read(path)?;
    let envelope: serde_json::Value = serde_json::from_slice(&raw)?;
    let content = envelope["content"]
        .as_str()
        .ok_or("Missing scene content")?;
    let validated = physics_studio_rust::scene::validate_response(serde_json::from_str(content)?)?;
    println!("{}", serde_json::to_string(&validated)?);
    Ok(())
}
