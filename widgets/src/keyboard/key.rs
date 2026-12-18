use iced::keyboard;
use serde::{Deserialize, Serialize, de::VariantAccess, ser::SerializeStruct};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyModifier {
    #[default]
    Shift = 1,
    Control = 2,
    Alt = 3,
    ShiftControl = 4,
    ShiftAlt = 5,
    ControlAlt = 6,
}

impl KeyModifier {
    const NAME: &str = "modifiers";
    const SHIFT: &str = "Shift";
    const CONTROL: &str = "Ctrl";
    const ALT: &str = "Alt";
    const SHIFT_CONTROL: &str = "Shift + Ctrl";
    const SHIFT_ALT: &str = "Shift + Alt";
    const CONTROL_ALT: &str = "Ctrl + Alt";
    const VARIANTS: &[&str] = &[
        Self::SHIFT,
        Self::CONTROL,
        Self::ALT,
        Self::SHIFT_CONTROL,
        Self::SHIFT_ALT,
        Self::CONTROL_ALT,
    ];

    pub fn from_modifiers(value: keyboard::Modifiers) -> Option<Self> {
        if value.shift() && value.command() {
            Some(KeyModifier::ShiftControl)
        } else if value.shift() && value.alt() {
            Some(KeyModifier::ShiftAlt)
        } else if value.command() && value.alt() {
            Some(KeyModifier::ControlAlt)
        } else if value.shift() {
            Some(KeyModifier::Shift)
        } else if value.command() {
            Some(KeyModifier::Control)
        } else if value.alt() {
            Some(KeyModifier::Alt)
        } else {
            None
        }
    }

    pub fn shift(&self) -> bool {
        matches!(self, Self::ShiftControl | Self::Shift | Self::ShiftAlt)
    }

    pub fn command(&self) -> bool {
        matches!(self, Self::Control | Self::ShiftControl | Self::ControlAlt)
    }

    pub fn alt(&self) -> bool {
        matches!(self, Self::Alt | Self::ShiftAlt | Self::ControlAlt)
    }
}

impl From<KeyModifier> for keyboard::Modifiers {
    fn from(value: KeyModifier) -> Self {
        use keyboard::Modifiers;

        match value {
            KeyModifier::Alt => Modifiers::ALT,
            KeyModifier::Shift => Modifiers::SHIFT,
            KeyModifier::Control => Modifiers::COMMAND,
            KeyModifier::ShiftControl => Modifiers::SHIFT & Modifiers::COMMAND,
            KeyModifier::ShiftAlt => Modifiers::SHIFT & Modifiers::ALT,
            KeyModifier::ControlAlt => Modifiers::COMMAND & Modifiers::ALT,
        }
    }
}

impl std::fmt::Display for KeyModifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Control => Self::CONTROL,
                Self::ControlAlt => Self::CONTROL_ALT,
                Self::Shift => Self::SHIFT,
                Self::ShiftAlt => Self::SHIFT_ALT,
                Self::ShiftControl => Self::SHIFT_CONTROL,
                Self::Alt => Self::ALT,
            }
        )
    }
}

impl Serialize for KeyModifier {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Shift => serializer.serialize_unit_variant(Self::NAME, *self as _, Self::SHIFT),
            Self::Control => {
                serializer.serialize_unit_variant(Self::NAME, *self as _, Self::CONTROL)
            }
            Self::Alt => serializer.serialize_unit_variant(Self::NAME, *self as _, Self::ALT),
            Self::ShiftControl => {
                serializer.serialize_unit_variant(Self::NAME, *self as _, Self::SHIFT_CONTROL)
            }
            Self::ShiftAlt => {
                serializer.serialize_unit_variant(Self::NAME, *self as _, Self::SHIFT_ALT)
            }
            Self::ControlAlt => {
                serializer.serialize_unit_variant(Self::NAME, *self as _, Self::CONTROL_ALT)
            }
        }
    }
}

impl<'de> Deserialize<'de> for KeyModifier {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{self, Visitor};

        struct ModifierVisitor;

        impl<'de> Visitor<'de> for ModifierVisitor {
            type Value = KeyModifier;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(formatter, "{} variants", KeyModifier::NAME)
            }

            fn visit_enum<A>(self, data: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::EnumAccess<'de>,
            {
                let (variant, access) = data.variant::<String>()?;

                match variant.as_str() {
                    KeyModifier::SHIFT => {
                        access.unit_variant()?;
                        Ok(KeyModifier::Shift)
                    }
                    KeyModifier::CONTROL => {
                        access.unit_variant()?;
                        Ok(KeyModifier::Control)
                    }
                    KeyModifier::ALT => {
                        access.unit_variant()?;
                        Ok(KeyModifier::Alt)
                    }
                    KeyModifier::SHIFT_CONTROL => {
                        access.unit_variant()?;
                        Ok(KeyModifier::ShiftControl)
                    }
                    KeyModifier::SHIFT_ALT => {
                        access.unit_variant()?;
                        Ok(KeyModifier::ShiftAlt)
                    }
                    KeyModifier::CONTROL_ALT => {
                        access.unit_variant()?;
                        Ok(KeyModifier::ControlAlt)
                    }
                    _ => Err(de::Error::unknown_variant(&variant, KeyModifier::VARIANTS)),
                }
            }
        }

        deserializer.deserialize_enum(Self::NAME, Self::VARIANTS, ModifierVisitor)
    }
}

fn serialize_named<S: serde::Serializer>(
    serializer: S,
    named: keyboard::key::Named,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&format!("{named:?}"))
}

fn _deserialize_named<'de, D>(deserializer: D) -> Result<keyboard::key::Named, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    parse_named(&s).map_err(serde::de::Error::custom)
}

fn _deserialize_unidentified<'de, D>(deserializer: D) -> Result<keyboard::Key, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;

    match s.as_str() {
        "Unidentified" => Ok(keyboard::Key::Unidentified),
        _ => Err(serde::de::Error::custom("unknown key")),
    }
}

fn parse_named(s: &str) -> Result<keyboard::key::Named, String> {
    use keyboard::key::Named;

    // todo: Not my best, I admit
    match s {
        "Alt" => Ok(Named::Alt),
        "AltGraph" => Ok(Named::AltGraph),
        "CapsLock" => Ok(Named::CapsLock),
        "Control" => Ok(Named::Control),
        "Fn" => Ok(Named::Fn),
        "FnLock" => Ok(Named::FnLock),
        "NumLock" => Ok(Named::NumLock),
        "ScrollLock" => Ok(Named::ScrollLock),
        "Shift" => Ok(Named::Shift),
        "Symbol" => Ok(Named::Symbol),
        "SymbolLock" => Ok(Named::SymbolLock),
        "Meta" => Ok(Named::Meta),
        "Hyper" => Ok(Named::Hyper),
        "Super" => Ok(Named::Super),
        "Enter" => Ok(Named::Enter),
        "Tab" => Ok(Named::Tab),
        "Space" => Ok(Named::Space),
        "ArrowDown" => Ok(Named::ArrowDown),
        "ArrowLeft" => Ok(Named::ArrowLeft),
        "ArrowRight" => Ok(Named::ArrowRight),
        "ArrowUp" => Ok(Named::ArrowUp),
        "End" => Ok(Named::End),
        "Home" => Ok(Named::Home),
        "PageDown" => Ok(Named::PageDown),
        "PageUp" => Ok(Named::PageUp),
        "Backspace" => Ok(Named::Backspace),
        "Clear" => Ok(Named::Clear),
        "Copy" => Ok(Named::Copy),
        "CrSel" => Ok(Named::CrSel),
        "Cut" => Ok(Named::Cut),
        "Delete" => Ok(Named::Delete),
        "EraseEof" => Ok(Named::EraseEof),
        "ExSel" => Ok(Named::ExSel),
        "Insert" => Ok(Named::Insert),
        "Paste" => Ok(Named::Paste),
        "Redo" => Ok(Named::Redo),
        "Undo" => Ok(Named::Undo),
        "Accept" => Ok(Named::Accept),
        "Again" => Ok(Named::Again),
        "Attn" => Ok(Named::Attn),
        "Cancel" => Ok(Named::Cancel),
        "ContextMenu" => Ok(Named::ContextMenu),
        "Escape" => Ok(Named::Escape),
        "Execute" => Ok(Named::Execute),
        "Find" => Ok(Named::Find),
        "Help" => Ok(Named::Help),
        "Pause" => Ok(Named::Pause),
        "Play" => Ok(Named::Play),
        "Props" => Ok(Named::Props),
        "Select" => Ok(Named::Select),
        "ZoomIn" => Ok(Named::ZoomIn),
        "ZoomOut" => Ok(Named::ZoomOut),
        "BrightnessDown" => Ok(Named::BrightnessDown),
        "BrightnessUp" => Ok(Named::BrightnessUp),
        "Eject" => Ok(Named::Eject),
        "LogOff" => Ok(Named::LogOff),
        "Power" => Ok(Named::Power),
        "PowerOff" => Ok(Named::PowerOff),
        "PrintScreen" => Ok(Named::PrintScreen),
        "Hibernate" => Ok(Named::Hibernate),
        "Standby" => Ok(Named::Standby),
        "WakeUp" => Ok(Named::WakeUp),
        "AllCandidates" => Ok(Named::AllCandidates),
        "Alphanumeric" => Ok(Named::Alphanumeric),
        "CodeInput" => Ok(Named::CodeInput),
        "Compose" => Ok(Named::Compose),
        "Convert" => Ok(Named::Convert),
        "FinalMode" => Ok(Named::FinalMode),
        "GroupFirst" => Ok(Named::GroupFirst),
        "GroupLast" => Ok(Named::GroupLast),
        "GroupNext" => Ok(Named::GroupNext),
        "GroupPrevious" => Ok(Named::GroupPrevious),
        "ModeChange" => Ok(Named::ModeChange),
        "NextCandidate" => Ok(Named::NextCandidate),
        "NonConvert" => Ok(Named::NonConvert),
        "PreviousCandidate" => Ok(Named::PreviousCandidate),
        "Process" => Ok(Named::Process),
        "SingleCandidate" => Ok(Named::SingleCandidate),
        "HangulMode" => Ok(Named::HangulMode),
        "HanjaMode" => Ok(Named::HanjaMode),
        "JunjaMode" => Ok(Named::JunjaMode),
        "Eisu" => Ok(Named::Eisu),
        "Hankaku" => Ok(Named::Hankaku),
        "Hiragana" => Ok(Named::Hiragana),
        "HiraganaKatakana" => Ok(Named::HiraganaKatakana),
        "KanaMode" => Ok(Named::KanaMode),
        "KanjiMode" => Ok(Named::KanjiMode),
        "Katakana" => Ok(Named::Katakana),
        "Romaji" => Ok(Named::Romaji),
        "Zenkaku" => Ok(Named::Zenkaku),
        "ZenkakuHankaku" => Ok(Named::ZenkakuHankaku),
        "Soft1" => Ok(Named::Soft1),
        "Soft2" => Ok(Named::Soft2),
        "Soft3" => Ok(Named::Soft3),
        "Soft4" => Ok(Named::Soft4),
        "ChannelDown" => Ok(Named::ChannelDown),
        "ChannelUp" => Ok(Named::ChannelUp),
        "Close" => Ok(Named::Close),
        "MailForward" => Ok(Named::MailForward),
        "MailReply" => Ok(Named::MailReply),
        "MailSend" => Ok(Named::MailSend),
        "MediaClose" => Ok(Named::MediaClose),
        "MediaFastForward" => Ok(Named::MediaFastForward),
        "MediaPause" => Ok(Named::MediaPause),
        "MediaPlay" => Ok(Named::MediaPlay),
        "MediaPlayPause" => Ok(Named::MediaPlayPause),
        "MediaRecord" => Ok(Named::MediaRecord),
        "MediaRewind" => Ok(Named::MediaRewind),
        "MediaStop" => Ok(Named::MediaStop),
        "MediaTrackNext" => Ok(Named::MediaTrackNext),
        "MediaTrackPrevious" => Ok(Named::MediaTrackPrevious),
        "New" => Ok(Named::New),
        "Open" => Ok(Named::Open),
        "Print" => Ok(Named::Print),
        "Save" => Ok(Named::Save),
        "SpellCheck" => Ok(Named::SpellCheck),
        "Key11" => Ok(Named::Key11),
        "Key12" => Ok(Named::Key12),
        "AudioBalanceLeft" => Ok(Named::AudioBalanceLeft),
        "AudioBalanceRight" => Ok(Named::AudioBalanceRight),
        "AudioBassBoostDown" => Ok(Named::AudioBassBoostDown),
        "AudioBassBoostToggle" => Ok(Named::AudioBassBoostToggle),
        "AudioBassBoostUp" => Ok(Named::AudioBassBoostUp),
        "AudioFaderFront" => Ok(Named::AudioFaderFront),
        "AudioFaderRear" => Ok(Named::AudioFaderRear),
        "AudioSurroundModeNext" => Ok(Named::AudioSurroundModeNext),
        "AudioTrebleDown" => Ok(Named::AudioTrebleDown),
        "AudioTrebleUp" => Ok(Named::AudioTrebleUp),
        "AudioVolumeDown" => Ok(Named::AudioVolumeDown),
        "AudioVolumeUp" => Ok(Named::AudioVolumeUp),
        "AudioVolumeMute" => Ok(Named::AudioVolumeMute),
        "MicrophoneToggle" => Ok(Named::MicrophoneToggle),
        "MicrophoneVolumeDown" => Ok(Named::MicrophoneVolumeDown),
        "MicrophoneVolumeUp" => Ok(Named::MicrophoneVolumeUp),
        "MicrophoneVolumeMute" => Ok(Named::MicrophoneVolumeMute),
        "SpeechCorrectionList" => Ok(Named::SpeechCorrectionList),
        "SpeechInputToggle" => Ok(Named::SpeechInputToggle),
        "LaunchApplication1" => Ok(Named::LaunchApplication1),
        "LaunchApplication2" => Ok(Named::LaunchApplication2),
        "LaunchCalendar" => Ok(Named::LaunchCalendar),
        "LaunchContacts" => Ok(Named::LaunchContacts),
        "LaunchMail" => Ok(Named::LaunchMail),
        "LaunchMediaPlayer" => Ok(Named::LaunchMediaPlayer),
        "LaunchMusicPlayer" => Ok(Named::LaunchMusicPlayer),
        "LaunchPhone" => Ok(Named::LaunchPhone),
        "LaunchScreenSaver" => Ok(Named::LaunchScreenSaver),
        "LaunchSpreadsheet" => Ok(Named::LaunchSpreadsheet),
        "LaunchWebBrowser" => Ok(Named::LaunchWebBrowser),
        "LaunchWebCam" => Ok(Named::LaunchWebCam),
        "LaunchWordProcessor" => Ok(Named::LaunchWordProcessor),
        "BrowserBack" => Ok(Named::BrowserBack),
        "BrowserFavorites" => Ok(Named::BrowserFavorites),
        "BrowserForward" => Ok(Named::BrowserForward),
        "BrowserHome" => Ok(Named::BrowserHome),
        "BrowserRefresh" => Ok(Named::BrowserRefresh),
        "BrowserSearch" => Ok(Named::BrowserSearch),
        "BrowserStop" => Ok(Named::BrowserStop),
        "AppSwitch" => Ok(Named::AppSwitch),
        "Call" => Ok(Named::Call),
        "Camera" => Ok(Named::Camera),
        "CameraFocus" => Ok(Named::CameraFocus),
        "EndCall" => Ok(Named::EndCall),
        "GoBack" => Ok(Named::GoBack),
        "GoHome" => Ok(Named::GoHome),
        "HeadsetHook" => Ok(Named::HeadsetHook),
        "LastNumberRedial" => Ok(Named::LastNumberRedial),
        "Notification" => Ok(Named::Notification),
        "MannerMode" => Ok(Named::MannerMode),
        "VoiceDial" => Ok(Named::VoiceDial),
        "TV" => Ok(Named::TV),
        "TV3DMode" => Ok(Named::TV3DMode),
        "TVAntennaCable" => Ok(Named::TVAntennaCable),
        "TVAudioDescription" => Ok(Named::TVAudioDescription),
        "TVAudioDescriptionMixDown" => Ok(Named::TVAudioDescriptionMixDown),
        "TVAudioDescriptionMixUp" => Ok(Named::TVAudioDescriptionMixUp),
        "TVContentsMenu" => Ok(Named::TVContentsMenu),
        "TVDataService" => Ok(Named::TVDataService),
        "TVInput" => Ok(Named::TVInput),
        "TVInputComponent1" => Ok(Named::TVInputComponent1),
        "TVInputComponent2" => Ok(Named::TVInputComponent2),
        "TVInputComposite1" => Ok(Named::TVInputComposite1),
        "TVInputComposite2" => Ok(Named::TVInputComposite2),
        "TVInputHDMI1" => Ok(Named::TVInputHDMI1),
        "TVInputHDMI2" => Ok(Named::TVInputHDMI2),
        "TVInputHDMI3" => Ok(Named::TVInputHDMI3),
        "TVInputHDMI4" => Ok(Named::TVInputHDMI4),
        "TVInputVGA1" => Ok(Named::TVInputVGA1),
        "TVMediaContext" => Ok(Named::TVMediaContext),
        "TVNetwork" => Ok(Named::TVNetwork),
        "TVNumberEntry" => Ok(Named::TVNumberEntry),
        "TVPower" => Ok(Named::TVPower),
        "TVRadioService" => Ok(Named::TVRadioService),
        "TVSatellite" => Ok(Named::TVSatellite),
        "TVSatelliteBS" => Ok(Named::TVSatelliteBS),
        "TVSatelliteCS" => Ok(Named::TVSatelliteCS),
        "TVSatelliteToggle" => Ok(Named::TVSatelliteToggle),
        "TVTerrestrialAnalog" => Ok(Named::TVTerrestrialAnalog),
        "TVTerrestrialDigital" => Ok(Named::TVTerrestrialDigital),
        "TVTimer" => Ok(Named::TVTimer),
        "AVRInput" => Ok(Named::AVRInput),
        "AVRPower" => Ok(Named::AVRPower),
        "ColorF0Red" => Ok(Named::ColorF0Red),
        "ColorF1Green" => Ok(Named::ColorF1Green),
        "ColorF2Yellow" => Ok(Named::ColorF2Yellow),
        "ColorF3Blue" => Ok(Named::ColorF3Blue),
        "ColorF4Grey" => Ok(Named::ColorF4Grey),
        "ColorF5Brown" => Ok(Named::ColorF5Brown),
        "ClosedCaptionToggle" => Ok(Named::ClosedCaptionToggle),
        "Dimmer" => Ok(Named::Dimmer),
        "DisplaySwap" => Ok(Named::DisplaySwap),
        "DVR" => Ok(Named::DVR),
        "Exit" => Ok(Named::Exit),
        "FavoriteClear0" => Ok(Named::FavoriteClear0),
        "FavoriteClear1" => Ok(Named::FavoriteClear1),
        "FavoriteClear2" => Ok(Named::FavoriteClear2),
        "FavoriteClear3" => Ok(Named::FavoriteClear3),
        "FavoriteRecall0" => Ok(Named::FavoriteRecall0),
        "FavoriteRecall1" => Ok(Named::FavoriteRecall1),
        "FavoriteRecall2" => Ok(Named::FavoriteRecall2),
        "FavoriteRecall3" => Ok(Named::FavoriteRecall3),
        "FavoriteStore0" => Ok(Named::FavoriteStore0),
        "FavoriteStore1" => Ok(Named::FavoriteStore1),
        "FavoriteStore2" => Ok(Named::FavoriteStore2),
        "FavoriteStore3" => Ok(Named::FavoriteStore3),
        "Guide" => Ok(Named::Guide),
        "GuideNextDay" => Ok(Named::GuideNextDay),
        "GuidePreviousDay" => Ok(Named::GuidePreviousDay),
        "Info" => Ok(Named::Info),
        "InstantReplay" => Ok(Named::InstantReplay),
        "Link" => Ok(Named::Link),
        "ListProgram" => Ok(Named::ListProgram),
        "LiveContent" => Ok(Named::LiveContent),
        "Lock" => Ok(Named::Lock),
        "MediaApps" => Ok(Named::MediaApps),
        "MediaAudioTrack" => Ok(Named::MediaAudioTrack),
        "MediaLast" => Ok(Named::MediaLast),
        "MediaSkipBackward" => Ok(Named::MediaSkipBackward),
        "MediaSkipForward" => Ok(Named::MediaSkipForward),
        "MediaStepBackward" => Ok(Named::MediaStepBackward),
        "MediaStepForward" => Ok(Named::MediaStepForward),
        "MediaTopMenu" => Ok(Named::MediaTopMenu),
        "NavigateIn" => Ok(Named::NavigateIn),
        "NavigateNext" => Ok(Named::NavigateNext),
        "NavigateOut" => Ok(Named::NavigateOut),
        "NavigatePrevious" => Ok(Named::NavigatePrevious),
        "NextFavoriteChannel" => Ok(Named::NextFavoriteChannel),
        "NextUserProfile" => Ok(Named::NextUserProfile),
        "OnDemand" => Ok(Named::OnDemand),
        "Pairing" => Ok(Named::Pairing),
        "PinPDown" => Ok(Named::PinPDown),
        "PinPMove" => Ok(Named::PinPMove),
        "PinPToggle" => Ok(Named::PinPToggle),
        "PinPUp" => Ok(Named::PinPUp),
        "PlaySpeedDown" => Ok(Named::PlaySpeedDown),
        "PlaySpeedReset" => Ok(Named::PlaySpeedReset),
        "PlaySpeedUp" => Ok(Named::PlaySpeedUp),
        "RandomToggle" => Ok(Named::RandomToggle),
        "RcLowBattery" => Ok(Named::RcLowBattery),
        "RecordSpeedNext" => Ok(Named::RecordSpeedNext),
        "RfBypass" => Ok(Named::RfBypass),
        "ScanChannelsToggle" => Ok(Named::ScanChannelsToggle),
        "ScreenModeNext" => Ok(Named::ScreenModeNext),
        "Settings" => Ok(Named::Settings),
        "SplitScreenToggle" => Ok(Named::SplitScreenToggle),
        "STBInput" => Ok(Named::STBInput),
        "STBPower" => Ok(Named::STBPower),
        "Subtitle" => Ok(Named::Subtitle),
        "Teletext" => Ok(Named::Teletext),
        "VideoModeNext" => Ok(Named::VideoModeNext),
        "Wink" => Ok(Named::Wink),
        "ZoomToggle" => Ok(Named::ZoomToggle),
        "F1" => Ok(Named::F1),
        "F2" => Ok(Named::F2),
        "F3" => Ok(Named::F3),
        "F4" => Ok(Named::F4),
        "F5" => Ok(Named::F5),
        "F6" => Ok(Named::F6),
        "F7" => Ok(Named::F7),
        "F8" => Ok(Named::F8),
        "F9" => Ok(Named::F9),
        "F10" => Ok(Named::F10),
        "F11" => Ok(Named::F11),
        "F12" => Ok(Named::F12),
        "F13" => Ok(Named::F13),
        "F14" => Ok(Named::F14),
        "F15" => Ok(Named::F15),
        "F16" => Ok(Named::F16),
        "F17" => Ok(Named::F17),
        "F18" => Ok(Named::F18),
        "F19" => Ok(Named::F19),
        "F20" => Ok(Named::F20),
        "F21" => Ok(Named::F21),
        "F22" => Ok(Named::F22),
        "F23" => Ok(Named::F23),
        "F24" => Ok(Named::F24),
        "F25" => Ok(Named::F25),
        "F26" => Ok(Named::F26),
        "F27" => Ok(Named::F27),
        "F28" => Ok(Named::F28),
        "F29" => Ok(Named::F29),
        "F30" => Ok(Named::F30),
        "F31" => Ok(Named::F31),
        "F32" => Ok(Named::F32),
        "F33" => Ok(Named::F33),
        "F34" => Ok(Named::F34),
        "F35" => Ok(Named::F35),
        _ => Err("unknown key".to_owned()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyPress {
    pub key: keyboard::Key,
    pub modifiers: Option<KeyModifier>,
}

impl std::fmt::Display for KeyPress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use keyboard::key::Key;

        let modifiers = match self.modifiers {
            Some(modifiers) => {
                format!("{} + ", modifiers)
            }
            None => String::default(),
        };

        write!(
            f,
            "{modifiers}{}",
            match &self.key {
                Key::Named(named) => format!("{named:?}"),
                Key::Character(character) => format!("{character}"),
                Key::Unidentified => "Unidentified".to_owned(),
            }
        )
    }
}

impl KeyPress {
    const NAME: &str = "keybinding";
    const KEY: &str = "key";
    const MODIFIERS: &str = KeyModifier::NAME;
    const FIELDS: &[&str] = &[Self::KEY, Self::MODIFIERS];

    pub fn new(key: keyboard::Key, modifiers: Option<KeyModifier>) -> Self {
        Self { key, modifiers }
    }

    pub fn with_modifiers(key: keyboard::Key, modifiers: keyboard::Modifiers) -> Self {
        Self::new(key, KeyModifier::from_modifiers(modifiers))
    }

    pub fn label(&self) -> String {
        use keyboard::key::Key;

        let modifiers = match self.modifiers {
            Some(modifiers) => {
                format!("{} + ", modifiers)
            }
            None => String::default(),
        };

        format!(
            "{modifiers}{}",
            match &self.key {
                Key::Named(named) => named_label(named),
                Key::Character(character) => format!("{character}"),
                Key::Unidentified => "Unidentified".to_owned(),
            }
        )
    }

    /// Returns `true` if `self.key` is a modifier
    pub fn is_modifier(&self) -> bool {
        use keyboard::key::Named;

        let keyboard::key::Key::Named(named) = self.key else {
            return false;
        };

        match named {
            Named::Shift | Named::Control | Named::Alt | Named::Super => true,
            _ => false,
        }
    }
}

impl Serialize for KeyPress {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::Serializer;

        struct KeyRef<'a>(&'a keyboard::Key);

        impl<'a> Serialize for KeyRef<'a> {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                use keyboard::key::Key;

                match self.0 {
                    Key::Unidentified => serializer.serialize_str("Unidentified"),
                    Key::Named(named) => serialize_named(serializer, *named),
                    Key::Character(c) => c.serialize(serializer),
                }
            }
        }

        let mut strt = serializer.serialize_struct(Self::NAME, Self::FIELDS.len())?;

        let key = KeyRef(&self.key);
        strt.serialize_field(Self::KEY, &key)?;

        strt.serialize_field(Self::MODIFIERS, &self.modifiers)?;

        strt.end()
    }
}

impl<'de> Deserialize<'de> for KeyPress {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{self, Visitor};

        struct KeyOwned(keyboard::Key);

        impl<'de> Deserialize<'de> for KeyOwned {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                struct KeyVisitor;

                impl<'de> Visitor<'de> for KeyVisitor {
                    type Value = KeyOwned;

                    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                        formatter.write_str(KeyPress::KEY)
                    }

                    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
                    where
                        E: de::Error,
                    {
                        if v == "Unidentified" {
                            return Ok(KeyOwned(keyboard::Key::Unidentified));
                        }

                        if let Ok(named) = parse_named(v) {
                            return Ok(KeyOwned(keyboard::Key::Named(named)));
                        }

                        // todo: Ideally, I'd know any invariant Key::Character has so I can
                        // check for that
                        let c = smol_str::SmolStr::from(v);

                        Ok(KeyOwned(keyboard::Key::Character(c)))
                    }
                }

                deserializer.deserialize_str(KeyVisitor)
            }
        }

        enum Fields {
            Key,
            Modifiers,
        }

        impl<'de> Deserialize<'de> for Fields {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                struct FieldVisitor;

                impl<'de> Visitor<'de> for FieldVisitor {
                    type Value = Fields;

                    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                        write!(
                            formatter,
                            "{} and/or {}",
                            KeyPress::KEY,
                            KeyPress::MODIFIERS
                        )
                    }

                    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
                    where
                        E: de::Error,
                    {
                        match v {
                            KeyPress::KEY => Ok(Fields::Key),
                            KeyPress::MODIFIERS => Ok(Fields::Modifiers),
                            _ => Err(de::Error::unknown_field(v, KeyPress::FIELDS)),
                        }
                    }
                }

                deserializer.deserialize_identifier(FieldVisitor)
            }
        }

        struct KeypressVisitor;

        impl<'de> Visitor<'de> for KeypressVisitor {
            type Value = KeyPress;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(formatter, "struct {}", KeyPress::NAME)
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let key: KeyOwned = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let modifiers = seq.next_element()?;

                Ok(KeyPress {
                    key: key.0,
                    modifiers,
                })
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut key = None;
                let mut modifiers = None;

                while let Some(val) = map.next_key()? {
                    match val {
                        Fields::Key => {
                            if key.is_some() {
                                return Err(de::Error::duplicate_field(KeyPress::KEY));
                            }

                            key = Some(map.next_value()?);
                        }
                        Fields::Modifiers => {
                            if modifiers.is_some() {
                                return Err(de::Error::duplicate_field(KeyPress::MODIFIERS));
                            }

                            modifiers = Some(map.next_value()?);
                        }
                    }
                }

                let key: KeyOwned = key.ok_or_else(|| de::Error::missing_field(KeyPress::KEY))?;

                Ok(KeyPress {
                    key: key.0,
                    modifiers,
                })
            }
        }

        deserializer.deserialize_struct(Self::NAME, Self::FIELDS, KeypressVisitor)
    }
}

fn named_label(named: &keyboard::key::Named) -> String {
    use keyboard::key::Named;

    let split_camel = |s: &str| {
        let mut res = String::new();

        for c in s.chars() {
            if c.is_ascii_uppercase() && !res.is_empty() {
                res.push(' ');
                res.push(c);
            } else {
                res.push(c)
            }
        }

        res
    };

    match named {
        Named::ArrowLeft => "\u{2190}",
        Named::ArrowRight => "\u{2192}",
        Named::ArrowUp => "\u{2191}",
        Named::ArrowDown => "\u{2193}",
        Named::Escape => "Esc",
        Named::MediaPlayPause => "Media Play/Pause",
        Named::MediaTrackNext => "Media Next",
        Named::MediaTrackPrevious => "Media Previous",
        other => return split_camel(&format!("{other:?}")),
    }
    .to_owned()
}
