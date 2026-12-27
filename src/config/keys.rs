use super::*;
use iced::keyboard;
use serde::ser::SerializeStruct;
use std::{
    collections::hash_map::{HashMap, Iter},
    hash::Hash,
};
use widgets::key::{KeyModifier, KeyPress};

#[derive(Debug, Clone, Deserialize)]
#[serde(from = "DeInner<A>")]
struct KeyStoreInner<A>
where
    A: Hash + Eq + Copy,
{
    keys: HashMap<KeyPress, A>,
    actions: HashMap<A, Vec<KeyPress>>,
    defaults: bool,
}

impl<A> KeyStoreInner<A>
where
    A: Hash + Eq + Copy,
{
    const NAME: &str = "bindings";
    const ACTIONS: &str = "actions";
    const DEFAULTS: &str = "defaults";
    const FIELDS: &[&str] = &[Self::ACTIONS, Self::DEFAULTS];

    fn new() -> Self {
        Self {
            keys: HashMap::default(),
            actions: HashMap::default(),
            defaults: false,
        }
    }

    fn defaults(actions: impl IntoIterator<Item = (KeyPress, A)>) -> Self {
        let mut new: KeyStoreInner<_> = actions.into_iter().collect();
        new.defaults = true;

        new
    }

    fn get(&self, key: &KeyPress) -> Option<&A> {
        self.keys.get(key)
    }

    /// Returns the first binding for the given action
    fn get_binding(&self, action: &A) -> Option<&KeyPress> {
        self.actions
            .get(action)
            .and_then(|bindings| bindings.first())
    }

    fn get_bindings<'a>(
        &'a self,
        actions: &'a [A],
    ) -> impl Iterator<Item = (&'a A, &'a [KeyPress])> {
        actions.iter().into_iter().map(|action| {
            (
                action,
                self.actions.get(action).map(Vec::as_slice).unwrap_or(&[]),
            )
        })
    }

    fn _iter_action(&self) -> Iter<'_, A, Vec<KeyPress>> {
        self.actions.iter()
    }

    // fn iter_keys(&self) -> Iter<'_, KeyPress, A> {
    //     self.keys.iter()
    // }

    fn insert(&mut self, key: KeyPress, action: A) {
        if let Some(previous) = self.keys.insert(key.clone(), action)
            && let Some(keys) = self.actions.get_mut(&previous)
        {
            keys.retain(|curr| key != *curr);
        }

        let keys = self.actions.entry(action).or_default();
        keys.push(key);

        self.defaults = false;
    }

    fn extend(&mut self, iter: impl IntoIterator<Item = (KeyPress, A)>) {
        for (key, action) in iter {
            self.insert(key, action);
        }
    }

    fn remove(&mut self, key: KeyPress) {
        if let Some(action) = self.keys.remove(&key)
            && let Some(keys) = self.actions.get_mut(&action)
        {
            keys.retain(|curr| key != *curr);
        }

        self.defaults = false;
    }

    fn clear(&mut self, action: A) {
        if let Some(keys) = self.actions.remove(&action) {
            for key in keys {
                self.remove(key)
            }
        };
    }
}

impl<A> FromIterator<(KeyPress, A)> for KeyStoreInner<A>
where
    A: Eq + Hash + Copy,
{
    fn from_iter<T: IntoIterator<Item = (KeyPress, A)>>(iter: T) -> Self {
        let mut new = KeyStoreInner::new();

        new.extend(iter);

        new
    }
}

impl<A> Serialize for KeyStoreInner<A>
where
    A: Hash + Eq + Copy + Serialize,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut strt = serializer.serialize_struct(Self::NAME, 2)?;
        strt.serialize_field(Self::ACTIONS, &self.actions)?;
        strt.serialize_field(Self::DEFAULTS, &(!self.defaults).then_some(false))?;
        strt.end()
    }
}

struct DeInner<A>
where
    A: Eq + Hash + Copy,
{
    actions: Option<HashMap<A, Vec<KeyPress>>>,
    defaults: Option<bool>,
}

impl<A> From<DeInner<A>> for KeyStoreInner<A>
where
    A: Eq + Hash + Copy,
{
    fn from(value: DeInner<A>) -> Self {
        let DeInner { actions, defaults } = value;

        let defaults = defaults.unwrap_or(true);

        let Some(actions) = actions else {
            if defaults {
                return KeyStoreInner::defaults(std::iter::empty());
            } else {
                return KeyStoreInner::new();
            }
        };

        let actions = actions
            .into_iter()
            .flat_map(|(action, keys)| keys.into_iter().map(move |key| (key, action)));

        if defaults {
            KeyStoreInner::defaults(actions)
        } else {
            actions.collect()
        }
    }
}

impl<'de, A: Deserialize<'de>> Deserialize<'de> for DeInner<A>
where
    A: Eq + Hash + Copy + Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{self, Visitor};

        #[derive(Deserialize)]
        #[serde(field_identifier, rename_all = "lowercase")]
        enum Field {
            Actions,
            Defaults,
        }

        struct InnerVisitor<A>
        where
            A: Eq + Hash + Copy,
        {
            _phantom: std::marker::PhantomData<A>,
        }

        impl<'de, Act> Visitor<'de> for InnerVisitor<Act>
        where
            Act: Eq + Hash + Copy + Deserialize<'de>,
        {
            type Value = DeInner<Act>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str(KeyStoreInner::<Act>::NAME)
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let actions = seq.next_element()?;
                let defaults = seq.next_element()?;

                Ok(DeInner { actions, defaults })
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut actions = None;
                let mut defaults = None;

                while let Some(key) = map.next_key()? {
                    match key {
                        Field::Actions => {
                            if actions.is_some() {
                                return Err(de::Error::duplicate_field(
                                    KeyStoreInner::<Act>::ACTIONS,
                                ));
                            }

                            actions = Some(map.next_value()?);
                        }
                        Field::Defaults => {
                            if defaults.is_some() {
                                return Err(de::Error::duplicate_field(
                                    KeyStoreInner::<Act>::DEFAULTS,
                                ));
                            }

                            defaults = Some(map.next_value()?);
                        }
                    }
                }

                Ok(DeInner { actions, defaults })
            }
        }

        deserializer.deserialize_struct(
            KeyStoreInner::<A>::NAME,
            KeyStoreInner::<A>::FIELDS,
            InnerVisitor {
                _phantom: std::marker::PhantomData,
            },
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default = "KeyStore::defaults")]
pub struct KeyStore {
    #[serde(rename = "general")]
    home: KeyStoreInner<HomeAction>,
    player: KeyStoreInner<PlayerAction>,
    settings: KeyStoreInner<SettingsAction>,
}

impl KeyStore {
    pub fn new() -> Self {
        Self {
            home: KeyStoreInner::new(),
            player: KeyStoreInner::new(),
            settings: KeyStoreInner::new(),
        }
    }

    pub(super) fn defaults() -> Self {
        Self {
            home: KeyStoreInner::defaults(home()),
            player: KeyStoreInner::defaults(player()),
            settings: KeyStoreInner::defaults(settings()),
        }
    }

    pub fn action(&self, keypress: KeyPress, screen: Screen) -> Option<Action> {
        match screen {
            Screen::Home => self.home.get(&keypress).copied().map(Action::Home),
            Screen::Player => self.player.get(&keypress).copied().map(Action::Player),
            Screen::Settings => self.settings.get(&keypress).copied().map(Action::Settings),
        }
    }

    pub fn home<'a>(
        &'a self,
        actions: &'a [HomeAction],
    ) -> impl Iterator<Item = (&'a HomeAction, &'a [KeyPress])> {
        self.home.get_bindings(actions)
    }

    pub fn home_all(&self) -> impl Iterator<Item = (&HomeAction, &[KeyPress])> {
        self.home(HomeAction::VARIANTS)
    }

    pub fn player<'a>(
        &'a self,
        actions: &'a [PlayerAction],
    ) -> impl Iterator<Item = (&'a PlayerAction, &'a [KeyPress])> {
        self.player.get_bindings(actions)
    }

    pub fn player_all(&self) -> impl Iterator<Item = (&PlayerAction, &[KeyPress])> {
        self.player(PlayerAction::VARIANTS)
    }

    pub fn settings<'a>(
        &'a self,
        actions: &'a [SettingsAction],
    ) -> impl Iterator<Item = (&'a SettingsAction, &'a [KeyPress])> {
        self.settings.get_bindings(actions)
    }

    pub fn settings_all(&self) -> impl Iterator<Item = (&SettingsAction, &[KeyPress])> {
        self.settings(SettingsAction::VARIANTS)
    }

    pub fn get_home(&self, key: &KeyPress) -> Option<&HomeAction> {
        self.home.get(key)
    }

    pub fn get_player(&self, key: &KeyPress) -> Option<&PlayerAction> {
        self.player.get(key)
    }

    pub fn get_home_binding(&self, action: HomeAction) -> Option<&KeyPress> {
        self.home.get_binding(&action)
    }

    pub fn get_settings(&self, key: &KeyPress) -> Option<&SettingsAction> {
        self.settings.get(key)
    }

    pub fn insert_home(&mut self, key: KeyPress, action: HomeAction) {
        self.home.insert(key, action);
    }

    pub fn insert_player(&mut self, key: KeyPress, action: PlayerAction) {
        self.player.insert(key, action);
    }

    pub fn insert_settings(&mut self, key: KeyPress, action: SettingsAction) {
        self.settings.insert(key, action);
    }

    pub fn remove_home(&mut self, key: KeyPress) {
        self.home.remove(key);
    }

    pub fn remove_player(&mut self, key: KeyPress) {
        self.player.remove(key);
    }

    pub fn remove_settings(&mut self, key: KeyPress) {
        self.settings.remove(key);
    }

    pub fn clear_home(&mut self, action: HomeAction) {
        self.home.clear(action);
    }

    pub fn clear_player(&mut self, action: PlayerAction) {
        self.player.clear(action);
    }

    pub fn clear_settings(&mut self, action: SettingsAction) {
        self.settings.clear(action);
    }

    pub fn is_defaults(&self) -> bool {
        let Self {
            home,
            player,
            settings,
        } = self;

        home.defaults && player.defaults && settings.defaults
    }
}

fn home() -> impl Iterator<Item = (KeyPress, HomeAction)> {
    use keyboard::{Key, key::Named};
    let key = KeyPress::new;

    [
        (key(Key::Named(Named::F5), None), HomeAction::RefreshContent),
        (
            key(Key::Named(Named::F5), Some(KeyModifier::Shift)),
            HomeAction::Refresh,
        ),
        (
            key(Key::Named(Named::ArrowLeft), Some(KeyModifier::Alt)),
            HomeAction::Back,
        ),
        (
            key(Key::Named(Named::ArrowRight), Some(KeyModifier::Alt)),
            HomeAction::Forward,
        ),
        (
            key(Key::Named(Named::BrowserForward), None),
            HomeAction::Forward,
        ),
        (key(Key::Named(Named::BrowserBack), None), HomeAction::Back),
        (
            key(Key::Character("l".into()), None),
            HomeAction::LayoutToggle,
        ),
        (
            key(Key::Character("r".into()), Some(KeyModifier::Shift)),
            HomeAction::Refresh,
        ),
        (
            key(Key::Character("r".into()), None),
            HomeAction::RefreshContent,
        ),
        (
            key(Key::Character("s".into()), Some(KeyModifier::Control)),
            HomeAction::SettingsOpen,
        ),
        (
            key(Key::Character("/".into()), None),
            HomeAction::SearchToggle,
        ),
        (
            key(Key::Character("f".into()), Some(KeyModifier::Control)),
            HomeAction::SearchToggle,
        ),
        (key(Key::Named(Named::Escape), None), HomeAction::CloseModal),
        (
            key(Key::Character("p".into()), None),
            HomeAction::SelectionStart,
        ),
        (
            key(Key::Character("w".into()), Some(KeyModifier::Shift)),
            HomeAction::WishNew,
        ),
    ]
    .into_iter()
}

fn player() -> impl Iterator<Item = (KeyPress, PlayerAction)> {
    use keyboard::{Key, key::Named};
    let key = KeyPress::new;

    [
        (
            key(Key::Named(Named::ArrowLeft), Some(KeyModifier::Alt)),
            PlayerAction::Back,
        ),
        (
            key(Key::Named(Named::BrowserBack), None),
            PlayerAction::Back,
        ),
        (
            key(Key::Named(Named::Space), None),
            PlayerAction::PlayToggle,
        ),
        (
            key(Key::Named(Named::MediaPlayPause), None),
            PlayerAction::PlayToggle,
        ),
        (
            key(Key::Named(Named::ArrowLeft), Some(KeyModifier::Control)),
            PlayerAction::PlayPrevious,
        ),
        (
            key(Key::Named(Named::MediaTrackPrevious), None),
            PlayerAction::PlayPrevious,
        ),
        (
            key(Key::Named(Named::ArrowRight), Some(KeyModifier::Control)),
            PlayerAction::PlayNext,
        ),
        (
            key(Key::Named(Named::MediaTrackNext), None),
            PlayerAction::PlayNext,
        ),
        (
            key(Key::Named(Named::Enter), None),
            PlayerAction::FullscreenToggle,
        ),
        (key(Key::Named(Named::Escape), None), PlayerAction::Exit),
        (
            key(Key::Character("f".into()), None),
            PlayerAction::FullscreenToggle,
        ),
        (
            key(Key::Named(Named::ArrowLeft), Some(KeyModifier::Shift)),
            PlayerAction::SeekBackShift,
        ),
        (
            key(Key::Named(Named::ArrowLeft), None),
            PlayerAction::SeekBack,
        ),
        (
            key(Key::Named(Named::ArrowRight), Some(KeyModifier::Shift)),
            PlayerAction::SeekFrontShift,
        ),
        (
            key(Key::Named(Named::ArrowRight), None),
            PlayerAction::SeekFront,
        ),
        (
            key(Key::Named(Named::ArrowUp), None),
            PlayerAction::VolumeIncrease,
        ),
        (
            key(Key::Named(Named::ArrowDown), None),
            PlayerAction::VolumeDecrease,
        ),
        (
            key(Key::Character("m".into()), None),
            PlayerAction::MuteToggle,
        ),
        (
            key(Key::Character("c".into()), None),
            PlayerAction::SpeedIncrease,
        ),
        (
            key(Key::Named(Named::PlaySpeedUp), None),
            PlayerAction::SpeedIncrease,
        ),
        (
            key(Key::Character("x".into()), None),
            PlayerAction::SpeedDecrease,
        ),
        (
            key(Key::Named(Named::PlaySpeedDown), None),
            PlayerAction::SpeedDecrease,
        ),
        (
            key(Key::Character("z".into()), None),
            PlayerAction::SpeedReset,
        ),
        (
            key(Key::Named(Named::PlaySpeedReset), None),
            PlayerAction::SpeedReset,
        ),
        (
            key(Key::Character("s".into()), Some(KeyModifier::Control)),
            PlayerAction::VideoConfig,
        ),
        (
            key(Key::Character("s".into()), None),
            PlayerAction::SubtitlesToggle,
        ),
        (
            key(Key::Named(Named::Subtitle), None),
            PlayerAction::SubtitlesToggle,
        ),
        (
            key(Key::Character("b".into()), Some(KeyModifier::Shift)),
            PlayerAction::VideoCommentNew,
        ),
        (
            key(Key::Character("b".into()), None),
            PlayerAction::VideoComment,
        ),
        (
            key(Key::Character("p".into()), None),
            PlayerAction::PlaylistToggle,
        ),
    ]
    .into_iter()
}

fn settings() -> impl Iterator<Item = (KeyPress, SettingsAction)> {
    use keyboard::{Key, key::Named};
    let key = KeyPress::new;

    [
        (key(Key::Named(Named::Escape), None), SettingsAction::Cancel),
        (key(Key::Named(Named::ArrowUp), None), SettingsAction::Up),
        (
            key(Key::Named(Named::ArrowDown), None),
            SettingsAction::Down,
        ),
        (
            key(Key::Character("/".into()), None),
            SettingsAction::Search,
        ),
        (
            key(Key::Character("f".into()), Some(KeyModifier::Control)),
            SettingsAction::Search,
        ),
    ]
    .into_iter()
}
