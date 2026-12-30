//! What the board keeps in flash: its settings, written by `tools/flash.sh`, and the WiFi of the home.

use std::net::Ipv4Addr;

use esp_idf_svc::nvs::{
    EspCustomNvsPartition, EspDefaultNvsPartition, EspNvs, NvsDefault, NvsPartitionId,
};
use esp_idf_svc::sys::{ESP_ERR_NVS_NOT_FOUND, EspError};
use esp32_base_core::Network;

/// The network that the board creates to be set up.
#[derive(Debug, Clone)]
pub struct Hotspot {
    /// Its name, or SSID.
    pub name: String,
    /// Its password. Without one, anybody near can read the WiFi password typed in the setup page.
    pub password: Option<String>,
    /// The address of the board in it.
    pub address: Ipv4Addr,
}

/// Settings of one board. A change needs `tools/flash.sh`, but no build.
#[derive(Debug, Clone)]
pub struct Settings {
    /// What the board is.
    pub model: String,
    /// The most that the radio may use, in dBm.
    pub wifi_power: u8,
    /// What to type in an app such as Google Home to add it, if it has Matter.
    pub pairing_code: Option<String>,
    /// How to reach it when it has no WiFi.
    pub hotspot: Hotspot,
}

impl Settings {
    /// Reads only [`Settings::wifi_power`].
    ///
    /// # Errors
    ///
    /// If the board was not written with `tools/flash.sh`.
    pub fn read_wifi_power() -> Result<u8, EspError> {
        let nvs = EspNvs::new(EspCustomNvsPartition::take("identity")?, "identity", false)?;
        nvs.get_u8("wifi_power")?
            .ok_or_else(EspError::from_infallible::<ESP_ERR_NVS_NOT_FOUND>)
    }

    /// Reads them from the `identity` partition.
    ///
    /// # Errors
    ///
    /// If the board was not written with `tools/flash.sh`.
    pub fn read() -> Result<Self, EspError> {
        let nvs = EspNvs::new(EspCustomNvsPartition::take("identity")?, "identity", false)?;
        let missing = EspError::from_infallible::<ESP_ERR_NVS_NOT_FOUND>;
        let text = |key| read_text(&nvs, key)?.ok_or_else(missing);
        Ok(Self {
            model: text("model")?,
            pairing_code: read_text(&nvs, "pair_code")?,
            wifi_power: nvs.get_u8("wifi_power")?.ok_or_else(missing)?,
            hotspot: Hotspot {
                name: text("setup_name")?,
                password: read_text(&nvs, "setup_pass")?,
                address: nvs.get_u32("setup_addr")?.ok_or_else(missing)?.into(),
            },
        })
    }
}

/// The network of the home. Whoever has the board can read it, unless it was built with `ENCRYPTED`.
#[expect(
    missing_debug_implementations,
    reason = "the storage of esp-idf-svc has none"
)]
pub struct NetworkStore(EspNvs<NvsDefault>);

impl NetworkStore {
    /// Opens the storage.
    ///
    /// # Errors
    ///
    /// If the flash fails.
    pub fn open(partition: EspDefaultNvsPartition) -> Result<Self, EspError> {
        EspNvs::new(partition, "network", true).map(Self)
    }

    /// The saved network, if there is one.
    ///
    /// # Errors
    ///
    /// If the flash fails.
    pub fn load(&self) -> Result<Option<Network>, EspError> {
        let name = read_text(&self.0, "name")?;
        let password = read_text(&self.0, "password")?;
        Ok(name
            .zip(password)
            .and_then(|(name, password)| Network::new(&name, &password).ok()))
    }

    /// Saves a network in the place of the previous one.
    ///
    /// # Errors
    ///
    /// If the flash fails.
    pub fn save(&self, network: &Network) -> Result<(), EspError> {
        // The name goes last: without it there is no network, if the power goes out in the middle.
        self.forget()?;
        self.0.set_str("password", network.password())?;
        self.0.set_str("name", network.name())
    }

    /// Whether the board has to open its setup page, because it cannot join the saved network.
    ///
    /// # Errors
    ///
    /// If the flash fails.
    pub fn needs_rescue(&self) -> Result<bool, EspError> {
        Ok(self.0.get_u8("rescue")?.is_some())
    }

    /// Changes the answer of [`NetworkStore::needs_rescue`], for after a restart.
    ///
    /// # Errors
    ///
    /// If the flash fails.
    pub fn set_rescue(&self, needed: bool) -> Result<(), EspError> {
        if needed {
            self.0.set_u8("rescue", 1)
        } else {
            self.0.remove("rescue").map(drop)
        }
    }

    /// Erases the saved network.
    ///
    /// # Errors
    ///
    /// If the flash fails.
    pub fn forget(&self) -> Result<(), EspError> {
        self.0.remove("name")?;
        self.0.remove("password")?;
        self.set_rescue(false)
    }
}

fn read_text<T: NvsPartitionId>(nvs: &EspNvs<T>, key: &str) -> Result<Option<String>, EspError> {
    let mut buffer = [0; 65];
    Ok(nvs.get_str(key, &mut buffer)?.map(String::from))
}
