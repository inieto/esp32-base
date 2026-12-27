use core::fmt;

/// What is running and on which chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildInfo {
    /// Project name.
    pub name: &'static str,
    /// Project version.
    pub version: &'static str,
    /// Chip the firmware was built for, such as `esp32c3`.
    pub chip: &'static str,
}

impl fmt::Display for BuildInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} on {}", self.name, self.version, self.chip)
    }
}

#[cfg(test)]
mod tests {
    extern crate alloc;
    use super::BuildInfo;
    use alloc::string::ToString;

    #[test]
    fn shows_name_version_and_chip() {
        let info = BuildInfo {
            name: "demo",
            version: "1.2.3",
            chip: "esp32c3",
        };
        assert_eq!(info.to_string(), "demo 1.2.3 on esp32c3");
    }
}
