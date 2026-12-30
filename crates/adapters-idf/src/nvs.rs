//! The partition where the board saves things, encrypted if it was built with `ENCRYPTED`.

use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::sys::EspError;

/// Opens it. Use this and not `EspDefaultNvsPartition::take`: with encryption, ESP-IDF writes a key in
/// an eFuse of a chip that has none, and that cannot be undone.
///
/// # Errors
///
/// If it is already open, if the flash fails, or if it is encrypted and the chip has no key.
pub fn open() -> Result<EspDefaultNvsPartition, EspError> {
    #[cfg(all(esp_idf_nvs_encryption, not(esp_idf_efuse_virtual)))]
    key::check()?;
    #[cfg(all(esp_idf_nvs_encryption, esp_idf_efuse_virtual))]
    key::simulate()?;
    EspDefaultNvsPartition::take()
}

#[cfg(esp_idf_nvs_encryption)]
mod key {
    #![expect(
        unsafe_code,
        reason = "esp-idf-svc has no safe wrapper for the eFuses or the encryption of the storage"
    )]

    use esp_idf_svc::sys::{
        CONFIG_NVS_SEC_HMAC_EFUSE_KEY_ID, ESP_ERR_NOT_FOUND, EspError,
        esp_efuse_block_t_EFUSE_BLK_KEY0, esp_efuse_get_key_purpose,
        esp_efuse_purpose_t_ESP_EFUSE_KEY_PURPOSE_HMAC_UP,
    };

    const BLOCK: u32 = esp_efuse_block_t_EFUSE_BLK_KEY0 + CONFIG_NVS_SEC_HMAC_EFUSE_KEY_ID;

    /// Fails if the chip has no key. It only reads.
    pub(super) fn check() -> Result<(), EspError> {
        // SAFETY: it takes a number, has no preconditions and only reads.
        let purpose = unsafe { esp_efuse_get_key_purpose(BLOCK) };
        if purpose == esp_efuse_purpose_t_ESP_EFUSE_KEY_PURPOSE_HMAC_UP {
            return Ok(());
        }
        log::error!("this chip has no key to encrypt with: see tools/encryption_key.sh");
        Err(EspError::from_infallible::<ESP_ERR_NOT_FOUND>())
    }

    /// Replaces the key of the chip, which the hardware cannot read from a simulated eFuse, with one
    /// that anybody can read here. The rest is the same as with a real key.
    #[cfg(esp_idf_efuse_virtual)]
    pub(super) fn simulate() -> Result<(), EspError> {
        use esp_idf_svc::sys::{esp, nvs_flash_register_security_scheme, nvs_sec_scheme_t};

        log::warn!("simulated eFuses and a test key: this protects nothing");
        log::warn!("without the test key: {:?}", check());
        let mut scheme = nvs_sec_scheme_t {
            nvs_flash_read_cfg: Some(read_test_key),
            ..Default::default()
        };
        // SAFETY: the pointer is valid during the call, and ESP-IDF copies what it points to.
        let code = unsafe { nvs_flash_register_security_scheme(&raw mut scheme) };
        esp!(code)
    }

    #[cfg(esp_idf_efuse_virtual)]
    extern "C" fn read_test_key(
        _: *const core::ffi::c_void,
        key: *mut esp_idf_svc::sys::nvs_sec_cfg_t,
    ) -> esp_idf_svc::sys::esp_err_t {
        // SAFETY: ESP-IDF calls it with a pointer to a structure that nobody else uses meanwhile.
        let Some(key) = (unsafe { key.as_mut() }) else {
            return esp_idf_svc::sys::ESP_ERR_INVALID_ARG;
        };
        key.eky = [1; 32];
        key.tky = [2; 32];
        esp_idf_svc::sys::ESP_OK
    }
}
