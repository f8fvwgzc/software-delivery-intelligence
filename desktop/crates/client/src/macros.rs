/// An enum whose values are words of the API. A word this app does not know yet is `Unrecognized`, so a
/// newer gateway never breaks an answer.
#[macro_export]
macro_rules! string_enum {
    ($(#[$meta:meta])* pub enum $name:ident { $($variant:ident = $word:literal,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
        pub enum $name {
            $($variant,)*
            /// A word this version of the app does not know.
            #[default]
            Unrecognized,
        }

        impl $name {
            /// Every word that is known, in the contract's order.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// The word of the API.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $word,)*
                    Self::Unrecognized => "unknown",
                }
            }

            /// The word as a person reads it: `waiting_for_approval` is "Waiting for approval".
            pub fn label(self) -> String {
                $crate::models::humanize(self.as_str())
            }
        }

        impl From<&str> for $name {
            fn from(word: &str) -> Self {
                match word {
                    $($word => Self::$variant,)*
                    _ => Self::Unrecognized,
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let word = std::borrow::Cow::<'de, str>::deserialize(deserializer)?;
                Ok(Self::from(word.as_ref()))
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use crate::models::ExecutionStatus;

    #[test]
    fn a_word_of_a_newer_server_is_kept_out_of_the_way() {
        let read = |word: &str| serde_json::from_value::<ExecutionStatus>(word.into()).unwrap();
        assert_eq!(read("hibernating"), ExecutionStatus::default());
        for status in ExecutionStatus::ALL {
            assert_eq!(read(status.as_str()), *status);
        }
    }
}
