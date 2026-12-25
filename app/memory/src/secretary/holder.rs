//! The registry of every store that holds a copy of a conversation's words or of its files.

/// A store holding a copy of a conversation's words, or of the files sent with them.
/// The sweep (`suzatary_lines::secretary::transcript::sweep`) empties each [`Fate::Deleted`] holder
/// in order.
/// A copy the sweep could not delete keeps the key alive for the next sweep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    /// The words opened in memory.
    Opened,
    /// The pages the box drew from the model's answers.
    Renders,
    /// The files the person sent with the words, less those another message holds.
    Uploads,
    /// The keys that open the sealed words, destroyed after every copy before them.
    Keys,
    /// The keys and the files in the vault's daily snapshots.
    Vault,
    /// The person's own Drive, where a file kept private was put.
    PrivateDrive,
    /// Other words that repeat these: the answer to them, a remembered fact.
    Retold,
    /// The proposals and briefings a conversation led to, pushed in the clear.
    DataHistory,
    /// The lines a device sealed and has not handed over, with their keys, on that device.
    DeviceLines,
    /// The model's provider, which was sent the words and the files.
    Provider,
}

/// What an erasure leaves in a holder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// The sweep deletes the copy before it destroys the key.
    Deleted,
    /// Out of the box's reach, for as long as this says.
    Remains(&'static str),
}

impl Holder {
    /// In the order the sweep empties them.
    pub const ALL: [Holder; 10] = [
        Holder::Opened,
        Holder::Renders,
        Holder::Uploads,
        Holder::Keys,
        Holder::Vault,
        Holder::PrivateDrive,
        Holder::Retold,
        Holder::DataHistory,
        Holder::DeviceLines,
        Holder::Provider,
    ];

    /// As the erase question names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Holder::Opened => "the words in memory",
            Holder::Renders => "the pages drawn from them",
            Holder::Keys => "the keys that open them",
            Holder::Uploads => "the files sent with them that no other message holds",
            Holder::Vault => "the keys and the files in the vault's encrypted snapshots on Drive",
            Holder::PrivateDrive => "a file you kept private, in your Drive",
            Holder::Retold => "the answers and the remembered facts that repeat them",
            Holder::DataHistory => {
                "the proposals and briefings it led to, in the data repository's history"
            }
            Holder::DeviceLines => "the lines a device wrote and has not handed over yet",
            Holder::Provider => "what Anthropic keeps of the requests that carried them",
        }
    }

    #[must_use]
    pub const fn fate(self) -> Fate {
        match self {
            Holder::Opened | Holder::Renders | Holder::Uploads | Holder::Keys => Fate::Deleted,
            // `scripts/vault-backup.sh` keeps seven daily snapshots.
            Holder::Vault => Fate::Remains("for up to seven days"),
            Holder::PrivateDrive => Fate::Remains("until you delete it there"),
            Holder::Retold => Fate::Remains("until each is erased or forgotten too"),
            Holder::DataHistory => Fate::Remains("until that history is rewritten"),
            // `web/src/stores/ownlines.ts` keeps them until the box answers; a revoked device's
            // wipe deletes them.
            Holder::DeviceLines => {
                Fate::Remains("on that device until it hands them over, or its wipe")
            }
            Holder::Provider => Fate::Remains("for as long as its terms say"),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::secretary::erasure::Erasure;

    /// Law: the erase question names every holder, and how long each copy out of reach stays.
    #[test]
    fn the_erase_question_names_every_holder_and_what_remains() {
        let asked = Erasure::for_good();
        for holder in super::Holder::ALL {
            let named = match holder.fate() {
                super::Fate::Deleted => holder.name().to_owned(),
                super::Fate::Remains(until) => format!("{}, {until}", holder.name()),
            };
            assert!(asked.contains(&named), "{named} is not in: {asked}");
        }
    }
}
