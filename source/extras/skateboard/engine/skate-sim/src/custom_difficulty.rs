//! User-owned difficulty values. Original collection hashes remain asset identities;
//! player-facing names describe verified consumers, not guessed original names.
use serde::{Deserialize, Serialize};
use skate_data::collections::{Collections, Field};
use std::{collections::BTreeMap, path::Path};

pub(crate) struct OptionSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub max: f32,
    pub step: f32,
    pub boolean: bool,
}
macro_rules! number {
    ($key:literal,$label:literal,$description:literal,$max:literal,$step:literal) => {
        OptionSpec {
            key: $key,
            label: $label,
            description: $description,
            max: $max,
            step: $step,
            boolean: false,
        }
    };
}
macro_rules! toggle {
    ($key:literal,$label:literal,$description:literal) => {
        OptionSpec {
            key: $key,
            label: $label,
            description: $description,
            max: 1.,
            step: 1.,
            boolean: true,
        }
    };
}
pub(crate) const OPTIONS: &[OptionSpec] = &[
    toggle!(
        "MotorEnabled",
        "Motor assistance",
        "Hold RB on suitable ground to drive toward the motor target speed."
    ),
    number!(
        "MotorTopSpeed",
        "Motor target speed (km/h)",
        "Target speed while motor assistance is enabled and RB is held.",
        2000.,
        1.
    ),
    toggle!(
        "AutoPushEnabled",
        "Automatic pushing",
        "Enable the native automatic-push behavior."
    ),
    number!(
        "HostPushStrength",
        "Push strength (x)",
        "Multiplies the speed gain requested by each push animation. 1x is stock. Push limits and the normal pushing speed ceiling still apply.",
        100.,
        0.25
    ),
    number!(
        "MaxPushDVStart",
        "Push increase limit at low speed (m/s)",
        "Caps the requested speed gain at low speed. Raising this alone does not make a push stronger; use Push strength.",
        100.,
        0.05
    ),
    number!(
        "MaxPushDVEnd",
        "Push increase limit at high speed (m/s)",
        "Caps the requested speed gain at high speed. Raising this alone does not make a push stronger; use Push strength.",
        100.,
        0.05
    ),
    number!(
        "PumpEffectFactor",
        "Pumping acceleration strength",
        "Scales speed gained by pumping transitions.",
        600.,
        0.5
    ),
    number!(
        "PumpEffectFactorAbsorption",
        "Pumping speed absorption",
        "Scales speed absorbed when compressing through transitions.",
        300.,
        0.25
    ),
    number!(
        "Hash_D77AFD320B6241C5",
        "Pumping acceleration limit",
        "Maximum acceleration per second allowed by the pumping controller.",
        400.,
        0.25
    ),
    number!(
        "Hash_09D1AEE3D7D8A4A7",
        "Pumping absorption limit",
        "Maximum speed absorption per second allowed by the pumping controller.",
        400.,
        0.25
    ),
    number!(
        "UnintentionalPumpScalar",
        "Unintentional pumping strength",
        "Scales pumping generated without the intentional-pump input.",
        30.,
        0.05
    ),
    toggle!(
        "JumpHeightOverrideEnabled",
        "Difficulty jump-height override",
        "Allow difficulty jump-height settings to override animation-provided heights."
    ),
    number!(
        "JumpMinHeight",
        "Minimum regular jump height (m)",
        "Lower height endpoint for regular jumps; speed curves also affect the result.",
        60.,
        0.05
    ),
    number!(
        "Hash_BE3F74F978D777E5",
        "Minimum jump from manual (m)",
        "Lower jump-height endpoint when the animation marks the trick as starting from a manual.",
        60.,
        0.05
    ),
    number!(
        "JumpMaxHeight",
        "Maximum jump height (m)",
        "Upper jump-height endpoint; speed curves also affect the result.",
        80.,
        0.05
    ),
    number!(
        "GrindLockDist",
        "Grind targeting distance (m)",
        "Distance used by airborne grind targeting. Larger values allow more assistance.",
        50.,
        0.05
    ),
    number!(
        "Hash_3097A69281990652",
        "Standard grind pop - low strength",
        "Lower vertical pop endpoint for 50-50, 5-0, backslash and darkslide exits.",
        100.,
        0.05
    ),
    number!(
        "Hash_FA4CDBAE0DFD1FAD",
        "Standard grind pop - high strength",
        "Upper vertical pop endpoint for 50-50, 5-0, backslash and darkslide exits.",
        100.,
        0.05
    ),
    number!(
        "Hash_B2B1170AFFC8AC69",
        "Boardslide pop - low strength",
        "Lower vertical pop endpoint when exiting a boardslide.",
        100.,
        0.05
    ),
    number!(
        "Hash_1B3E9F9C836D287D",
        "Boardslide pop - high strength",
        "Upper vertical pop endpoint when exiting a boardslide.",
        100.,
        0.05
    ),
    number!(
        "Hash_703829BD711E54DE",
        "Tipslide pop - low strength",
        "Lower vertical pop endpoint when exiting a nose/tail tipslide.",
        100.,
        0.05
    ),
    number!(
        "Hash_0F2473E9125079F0",
        "Tipslide pop - high strength",
        "Upper vertical pop endpoint when exiting a nose/tail tipslide.",
        100.,
        0.05
    ),
    toggle!(
        "EasyBodySpins",
        "Assisted body spins",
        "Enable the easier native airborne body-spin behavior."
    ),
    toggle!(
        "PerfectBodyFlips",
        "Assisted body flips",
        "Enable native perfect-flip assistance."
    ),
    number!(
        "MaxAutoBodySpinSpeed",
        "Automatic body-spin speed limit",
        "Maximum speed used by the automatic airborne body-spin calculation.",
        300.,
        0.25
    ),
    number!(
        "Hash_77AFCE78FE1206CA",
        "Speed wobble onset",
        "Speed threshold used to activate the board wobble system.",
        600.,
        0.5
    ),
    number!(
        "Hash_5B57F2CCCCEEF430",
        "Speed wobble strength",
        "Amplitude of board wobble above its activation threshold. Zero disables its amplitude.",
        30.,
        0.05
    ),
    number!(
        "Hash_84CB2F459F3FC811",
        "Manual correction angular-speed threshold",
        "Angular-speed threshold used by the manual balance correction calculation.",
        200.,
        0.1
    ),
    toggle!(
        "Hash_F8CBC0F5FEF2240E",
        "Manual corrective force",
        "Enable the native corrective-force branch during manuals."
    ),
    toggle!(
        "Hash_5548109D7B0CB70C",
        "Forgiving surface response",
        "Remap native surface categories using Easy's surface-assistance rule."
    ),
    toggle!(
        "WipeoutCheckForBadLanding",
        "Bail on bad landings",
        "Enable the bad-landing wipeout check."
    ),
    number!(
        "Hash_D978550D6DB4E6F7",
        "Bad-landing check scale",
        "Scales the native bad-landing check; this is not a general damage multiplier.",
        50.,
        0.05
    ),
    number!(
        "Wipeout_GroundXZAcceleration",
        "Ground-impact bail threshold",
        "Horizontal acceleration threshold used by ground wipeout checks.",
        400.,
        0.1
    ),
    toggle!(
        "Hash_CC890A3BDCF6290A",
        "Bail when compressed",
        "Enable the native squash/compression wipeout check."
    ),
    toggle!(
        "Hash_2B913C786BEFF4CD",
        "Bail when falling upside down",
        "Enable the airborne upside-down falling wipeout check."
    ),
];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tuning {
    pub values: BTreeMap<String, f32>,
}
impl Tuning {
    pub fn defaults(data: &Collections) -> Result<Self, String> {
        let mut values = BTreeMap::new();
        for o in OPTIONS {
            let v = if o.key == "HostPushStrength" {
                1.
            } else if o.boolean {
                u8::from(data.boolean("physics_mode", "easy", o.key)?) as f32
            } else {
                data.float("physics_mode", "easy", o.key)?
            };
            values.insert(o.key.into(), v);
        }
        Ok(Self { values })
    }
    pub fn load(root: &Path, data: &Collections) -> Result<Self, String> {
        let mut result = Self::defaults(data)?;
        let path =
            crate::difficulty::Difficulty::path(root).with_file_name("custom-difficulty.json");
        match std::fs::read(&path) {
            Ok(bytes) => {
                let saved: Self = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("Custom difficulty: {e}"))?;
                saved.validate()?;
                result.values.extend(saved.values);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
        Ok(result)
    }
    pub fn validate(&self) -> Result<(), String> {
        for (key, &value) in &self.values {
            let o = OPTIONS
                .iter()
                .find(|o| o.key == key)
                .ok_or_else(|| format!("Unknown custom difficulty field: {key}"))?;
            if !value.is_finite()
                || value < 0.
                || value > o.max
                || (o.boolean && value != 0. && value != 1.)
            {
                return Err(format!("Invalid value for {}", o.label));
            }
        }
        Ok(())
    }
    pub fn save(&self, root: &Path) -> Result<(), String> {
        self.validate()?;
        let path =
            crate::difficulty::Difficulty::path(root).with_file_name("custom-difficulty.json");
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let temp = path.with_extension("json.tmp");
        std::fs::write(
            &temp,
            serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::rename(temp, path).map_err(|e| e.to_string())
    }
    pub fn overlay(&self, data: &mut Collections) -> Result<(), String> {
        self.validate()?;
        let fields = self
            .values
            .iter()
            .map(|(key, &v)| {
                let o = OPTIONS.iter().find(|o| o.key == key).unwrap();
                (
                    key.clone(),
                    Field {
                        type_name: if o.boolean {
                            "EA::Reflection::Bool"
                        } else {
                            "EA::Reflection::Float"
                        }
                        .into(),
                        data: if o.boolean {
                            format!("{:02X}", v as u8)
                        } else {
                            format!("{:08X}", v.to_bits())
                        },
                        array: None,
                    },
                )
            })
            .collect();
        data.override_profile("physics_mode", "test", "easy", fields)
    }
    pub fn value(&self, index: usize) -> f32 {
        self.values.get(OPTIONS[index].key).copied().unwrap_or(0.)
    }
    pub fn adjust(&mut self, index: usize, direction: i32) {
        let o = &OPTIONS[index];
        let v = self.value(index);
        let v = if o.boolean {
            1. - v
        } else {
            (v + direction as f32 * o.step).clamp(0., o.max)
        };
        self.values.insert(o.key.into(), v);
    }
    pub fn set_fraction(&mut self, index: usize, fraction: f32) {
        let o = &OPTIONS[index];
        let v = ((fraction.clamp(0., 1.) * o.max / o.step).round() * o.step).clamp(0., o.max);
        self.values.insert(o.key.into(), v);
    }
    pub fn label(&self, index: usize) -> String {
        let o = &OPTIONS[index];
        let v = self.value(index);
        if o.boolean {
            format!("{}     {}", o.label, if v != 0. { "On" } else { "Off" })
        } else {
            format!("{}     {:.2}", o.label, v)
        }
    }
}
pub(crate) fn load_collections(root: &Path) -> Result<Collections, String> {
    let mut data = Collections::load(root)?;
    Tuning::load(root, &data)?.overlay(&mut data)?;
    Ok(data)
}
