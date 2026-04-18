use serde_json::Value;

pub const CURRICULUM_JSON: &str = include_str!("../resources/curriculum.json");

pub fn get_curriculum_parsed() -> Result<Value, String> {
    serde_json::from_str(CURRICULUM_JSON).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curriculum_version() {
        let v: Value = get_curriculum_parsed().unwrap();
        assert_eq!(v["version"], 1);
        assert!(v["courses"].as_array().unwrap().len() >= 3);
    }
}
