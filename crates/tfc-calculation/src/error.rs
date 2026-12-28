use std::fmt;

/// The ordinal status codes of the TypeScript `OutputCode` enum, as consumed
/// by the UI today. The discriminants are the wire values; do not reorder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum OutputCode {
    Success = 0,
    BadRequest = 1,
    InsufficientTotalMb = 2,
    InsufficientSpecificMineralMb = 3,
    Unfeasible = 4,
}

impl OutputCode {
    /// The numeric value the TypeScript UI compares against.
    pub fn ordinal(self) -> u8 {
        self as u8
    }
}

/// A material shortfall in millibuckets, optionally translated into whole
/// ingots when the caller supplied a usable `intervalMb`, mirroring the
/// TypeScript `ValidationService.formatShortfall`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortfall {
    pub mb: u32,
    pub ingots: Option<u32>,
}

impl Shortfall {
    pub(crate) fn measure(shortfall_mb: f64, interval_mb: Option<f64>) -> Self {
        let ingots = match interval_mb {
            // Mirror JS `!intervalMb || !Number.isFinite || !Number.isInteger || <= 0`:
            // only a positive finite integer interval produces the ingot hint.
            Some(interval) if interval.is_finite() && interval > 0.0 && interval.fract() == 0.0 => {
                Some((shortfall_mb / interval).ceil() as u32)
            }
            _ => None,
        };

        Self {
            // Both operands of the caller's subtraction are whole mB by
            // construction (`ceil` of an integer target minus an integer sum).
            mb: shortfall_mb as u32,
            ingots,
        }
    }
}

impl fmt::Display for Shortfall {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.ingots {
            Some(ingots) => {
                let plural = if ingots == 1 { "" } else { "s" };
                write!(
                    formatter,
                    "You are {}mB (about {ingots} ingot{plural}) short",
                    self.mb
                )
            }
            None => write!(formatter, "You are {}mB short", self.mb),
        }
    }
}

/// Status of a calculation, where each variant carries the context data the
/// TypeScript engine kept in its `statusContext` string. Displaying a status
/// reproduces that string exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalculationStatus {
    Success,
    TargetMbNotPositiveInteger,
    ComponentsRequired,
    InsufficientTotalMb {
        shortfall: Shortfall,
    },
    InsufficientSpecificMineralMb {
        mineral: String,
        shortfall: Shortfall,
    },
    Unfeasible,
}

impl CalculationStatus {
    /// Collapse the context-carrying variants onto the TypeScript `OutputCode`
    /// ordinals documented in the crate root.
    pub fn output_code(&self) -> OutputCode {
        match self {
            Self::Success => OutputCode::Success,
            Self::TargetMbNotPositiveInteger | Self::ComponentsRequired => OutputCode::BadRequest,
            Self::InsufficientTotalMb { .. } => OutputCode::InsufficientTotalMb,
            Self::InsufficientSpecificMineralMb { .. } => OutputCode::InsufficientSpecificMineralMb,
            Self::Unfeasible => OutputCode::Unfeasible,
        }
    }
}

impl fmt::Display for CalculationStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Success | Self::Unfeasible => Ok(()),
            Self::TargetMbNotPositiveInteger => {
                write!(formatter, "targetMb must be a positive integer")
            }
            Self::ComponentsRequired => write!(formatter, "components are required"),
            Self::InsufficientTotalMb { shortfall } => {
                write!(
                    formatter,
                    "Not enough total material available. {shortfall}"
                )
            }
            Self::InsufficientSpecificMineralMb { mineral, shortfall } => {
                write!(
                    formatter,
                    "Not enough {mineral} for minimum requirement. {shortfall}"
                )
            }
        }
    }
}

impl From<&CalculationStatus> for tfcc_types::CalculationStatus {
    fn from(status: &CalculationStatus) -> Self {
        match status {
            CalculationStatus::Success => Self::Success,
            CalculationStatus::TargetMbNotPositiveInteger
            | CalculationStatus::ComponentsRequired => Self::BadRequest,
            CalculationStatus::InsufficientTotalMb { .. } => Self::InsufficientTotalMb,
            CalculationStatus::InsufficientSpecificMineralMb { mineral, .. } => {
                Self::InsufficientSpecificMineralMb {
                    mineral: mineral.clone(),
                }
            }
            CalculationStatus::Unfeasible => Self::Unfeasible,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[test]
    fn output_code_ordinals_match_typescript_enum() {
        assert_eq!(OutputCode::Success.ordinal(), 0);
        assert_eq!(OutputCode::BadRequest.ordinal(), 1);
        assert_eq!(OutputCode::InsufficientTotalMb.ordinal(), 2);
        assert_eq!(OutputCode::InsufficientSpecificMineralMb.ordinal(), 3);
        assert_eq!(OutputCode::Unfeasible.ordinal(), 4);
    }

    #[rstest]
    #[case(CalculationStatus::Success, OutputCode::Success)]
    #[case(CalculationStatus::TargetMbNotPositiveInteger, OutputCode::BadRequest)]
    #[case(CalculationStatus::ComponentsRequired, OutputCode::BadRequest)]
    #[case(CalculationStatus::InsufficientTotalMb { shortfall: Shortfall { mb: 1, ingots: None } }, OutputCode::InsufficientTotalMb)]
    #[case(CalculationStatus::InsufficientSpecificMineralMb { mineral: "copper".into(), shortfall: Shortfall { mb: 1, ingots: None } }, OutputCode::InsufficientSpecificMineralMb)]
    #[case(CalculationStatus::Unfeasible, OutputCode::Unfeasible)]
    fn status_collapses_to_expected_output_code(
        #[case] status: CalculationStatus,
        #[case] expected: OutputCode,
    ) {
        assert_eq!(status.output_code(), expected);
    }

    #[test]
    fn shortfall_formats_like_typescript() {
        assert_eq!(
            Shortfall::measure(500.0, None).to_string(),
            "You are 500mB short"
        );
        assert_eq!(
            Shortfall::measure(180.0, Some(144.0)).to_string(),
            "You are 180mB (about 2 ingots) short"
        );
        assert_eq!(
            Shortfall::measure(100.0, Some(144.0)).to_string(),
            "You are 100mB (about 1 ingot) short"
        );
    }

    #[rstest]
    #[case(None, "You are 180mB short")]
    #[case(Some(0.0), "You are 180mB short")]
    #[case(Some(-144.0), "You are 180mB short")]
    #[case(Some(144.5), "You are 180mB short")]
    #[case(Some(f64::NAN), "You are 180mB short")]
    #[case(Some(f64::INFINITY), "You are 180mB short")]
    #[case(Some(144.0), "You are 180mB (about 2 ingots) short")]
    fn invalid_interval_drops_ingot_hint(#[case] interval_mb: Option<f64>, #[case] expected: &str) {
        assert_eq!(Shortfall::measure(180.0, interval_mb).to_string(), expected);
    }

    #[test]
    fn display_reproduces_typescript_status_context() {
        let status = CalculationStatus::InsufficientSpecificMineralMb {
            mineral: "copper".into(),
            shortfall: Shortfall::measure(180.0, Some(144.0)),
        };
        assert_eq!(
            status.to_string(),
            "Not enough copper for minimum requirement. You are 180mB (about 2 ingots) short"
        );

        let total = CalculationStatus::InsufficientTotalMb {
            shortfall: Shortfall::measure(500.0, None),
        };
        assert_eq!(
            total.to_string(),
            "Not enough total material available. You are 500mB short"
        );

        assert_eq!(
            CalculationStatus::TargetMbNotPositiveInteger.to_string(),
            "targetMb must be a positive integer"
        );
        assert_eq!(
            CalculationStatus::ComponentsRequired.to_string(),
            "components are required"
        );
    }

    #[rstest]
    #[case(CalculationStatus::Success, tfcc_types::CalculationStatus::Success)]
    #[case(
        CalculationStatus::TargetMbNotPositiveInteger,
        tfcc_types::CalculationStatus::BadRequest
    )]
    #[case(
        CalculationStatus::ComponentsRequired,
        tfcc_types::CalculationStatus::BadRequest
    )]
    #[case(CalculationStatus::InsufficientTotalMb { shortfall: Shortfall { mb: 1, ingots: None } }, tfcc_types::CalculationStatus::InsufficientTotalMb)]
    #[case(
        CalculationStatus::Unfeasible,
        tfcc_types::CalculationStatus::Unfeasible
    )]
    fn converts_to_shared_status_dto(
        #[case] status: CalculationStatus,
        #[case] expected: tfcc_types::CalculationStatus,
    ) {
        assert_eq!(tfcc_types::CalculationStatus::from(&status), expected);
    }

    #[test]
    fn converts_specific_mineral_status_with_mineral() {
        // Arrange
        let status = CalculationStatus::InsufficientSpecificMineralMb {
            mineral: "tin".into(),
            shortfall: Shortfall::measure(10.0, None),
        };

        // Act
        let dto = tfcc_types::CalculationStatus::from(&status);

        // Assert
        assert_eq!(
            dto,
            tfcc_types::CalculationStatus::InsufficientSpecificMineralMb {
                mineral: "tin".into()
            }
        );
    }
}
