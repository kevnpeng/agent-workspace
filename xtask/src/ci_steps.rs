pub const WORKFLOW: &str = ".github/workflows/ci.yml";

pub fn missing_checks<'a>(
    workflow: &str,
    checks: impl IntoIterator<Item = &'a str>,
) -> Vec<&'a str> {
    let commands: Vec<&str> = workflow
        .lines()
        .filter_map(|line| line.trim().trim_start_matches("- ").strip_prefix("run: "))
        .collect();
    checks
        .into_iter()
        .filter(|check| !commands.contains(&format!("cargo xtask check {check}").as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CHECKS;

    #[test]
    fn the_tests_step_notices_when_the_source_rules_step_is_gone() {
        let workflow = include_str!("../../.github/workflows/ci.yml");
        let missing = missing_checks(workflow, CHECKS.map(|(name, _)| name));
        assert!(missing.is_empty(), "{WORKFLOW} doesn't run {missing:?}");
    }

    #[test]
    fn a_check_without_its_own_step_is_missing() {
        let workflow = "
      - name: Formatting
        run: cargo xtask check formatting
      - run: cargo xtask check lints-and-more
      - name: cargo xtask check tests
      - run: cargo xtask check compile
";
        assert_eq!(
            missing_checks(workflow, ["formatting", "compile", "lints", "tests"]),
            ["lints", "tests"]
        );
    }
}
