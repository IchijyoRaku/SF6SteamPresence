use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rank {
    pub fighter: u8,
    pub league: i64,
    pub master: i64,
    pub rating: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Display {
    Off,
    Detailed,
    Tier,
    Division,
}

impl Display {
    pub(super) fn parse(value: &Value) -> Option<Self> {
        match value.as_str()? {
            "off" => Some(Self::Off),
            "detailed" => Some(Self::Detailed),
            "tier" => Some(Self::Tier),
            "division" => Some(Self::Division),
            _ => None,
        }
    }

    pub(super) fn format(self, rank: Rank) -> Option<String> {
        if self == Self::Off {
            return None;
        }
        // The game uses LeagueRankWithLevel IDs, not the smaller LeagueRank
        // enum. Its helper prefers a nonzero master_league over league_rank.
        let id = match rank.master {
            36 | 37 | 40..=42 => rank.master,
            _ => rank.league,
        };
        let name = match id {
            1..=35 => {
                let tiers = [
                    "Rookie", "Iron", "Bronze", "Silver", "Gold", "Platinum", "Diamond",
                ];
                let index = (id - 1) as usize;
                let tier = tiers[index / 5];
                if self != Self::Tier {
                    return Some(format!("{tier}{}", index % 5 + 1));
                }
                tier
            }
            39 => "未定级",
            36 | 37 | 40..=42 => {
                if self == Self::Detailed && rank.rating > 0 {
                    return Some(format!("MR{}", rank.rating));
                }
                match id {
                    37 => "Legend",
                    40 => "High Master",
                    41 => "Grand Master",
                    42 => "Ultimate Master",
                    // Some snapshots have a base Master rank before the
                    // separate tier arrives. Use the game's MR thresholds.
                    _ if rank.rating >= 1800 => "Ultimate Master",
                    _ if rank.rating >= 1700 => "Grand Master",
                    _ if rank.rating >= 1600 => "High Master",
                    _ => "Master",
                }
            }
            _ => return None,
        };
        Some(name.to_owned())
    }
}
