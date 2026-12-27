use std::fmt;

/// 一項檢查的結果。
#[derive(Debug)]
pub enum Outcome {
    Passed,
    Failed(Vec<String>),
    /// 這個插件用不到，或目前無法檢查
    Skipped(String),
}

impl From<Vec<String>> for Outcome {
    fn from(problems: Vec<String>) -> Self {
        if problems.is_empty() {
            Self::Passed
        } else {
            Self::Failed(problems)
        }
    }
}

/// 所有檢查的結果，依執行順序排列。
#[derive(Debug, Default)]
pub struct Report(Vec<(&'static str, Outcome)>);

impl Report {
    pub(crate) fn add(&mut self, name: &'static str, outcome: impl Into<Outcome>) {
        self.0.push((name, outcome.into()));
    }

    pub fn passed(&self) -> bool {
        !self
            .0
            .iter()
            .any(|(_, outcome)| matches!(outcome, Outcome::Failed(_)))
    }

    /// 沒有檢查的項目數量。
    pub fn skipped(&self) -> usize {
        self.0
            .iter()
            .filter(|(_, outcome)| matches!(outcome, Outcome::Skipped(_)))
            .count()
    }

    pub fn outcome(&self, name: &str) -> Option<&Outcome> {
        self.0
            .iter()
            .find(|(check, _)| *check == name)
            .map(|(_, outcome)| outcome)
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, outcome) in &self.0 {
            match outcome {
                Outcome::Passed => writeln!(f, "通過    {name}")?,
                Outcome::Skipped(reason) => writeln!(f, "略過    {name}：{reason}")?,
                Outcome::Failed(problems) => {
                    writeln!(f, "不符合  {name}")?;
                    for problem in problems {
                        writeln!(f, "        - {problem}")?;
                    }
                }
            }
        }
        f.write_str(if self.passed() {
            "結果：符合協定"
        } else {
            "結果：不符合協定"
        })
    }
}
