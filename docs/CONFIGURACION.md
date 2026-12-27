# Catálogo de configuración

Complemento de [PLAN.md](PLAN.md) · 2026-12-27 · **propuesta, sin aprobar**

Recorre todas las opciones de configuración de Meshtastic y dice qué hacemos con cada una. Se revisó
contra sus archivos `config.proto`, `module_config.proto`, `channel.proto` y `device_ui.proto`.
Se toman las ideas; no se copia código, porque Meshtastic es GPL-3.0.

Las secciones 11 a 13 hacen lo mismo con `prusa-mini-esp32cam` 1.1.0, revisado contra su código.

**✅ se adopta** · **🔁 se adapta** · **➖ queda afuera**

Los valores por defecto son propuestas nuestras, salvo donde dice "Meshtastic".

## 1. Cómo se define una opción

Cada opción se declara una sola vez en Rust, con tipo, rango, valor por defecto, unidad, si es
secreta y qué hace falta para aplicarla (nada, reiniciar el módulo o reiniciar el equipo). De esa
declaración salen el formulario web, la validación de la API, `openapi.json`, la consola serie y BLE,
y el backup. Nadie escribe la misma opción dos veces.

## 2. Dispositivo

| Opción nuestra | Meshtastic | | Notas |
|---|---|:-:|---|
| Rol | `role` | 🔁 | `cliente`, `router`, `gateway`, `sensor`, `rastreador`. Meshtastic tiene 13; varios son para su app o para TAK |
| Reenvío de mensajes | `rebroadcast_mode` | ✅ | Todos, sólo conocidos, sólo mis canales, ninguno |
| **Anuncio del nodo** | `node_info_broadcast_secs` | 🔁 | Ver abajo |
| **Zona horaria** | `tzdef` | ✅ | Formato POSIX. Lista por ciudad en la web. Por defecto `<-03>3` (Argentina) |
| **LED de latido** | `led_heartbeat_disabled` | 🔁 | `apagado`, `latido`, `estado`. En "estado" usa los patrones de la cámara (`status_led`): un destello por minuto si está todo bien, lento sin WiFi, doble si falla un servicio |
| Botón | `button_gpio` | 🔁 | Lo define la placa, con opción de cambiarlo |
| Buzzer | `buzzer_gpio`, `buzzer_mode` | ✅ | Todo, sólo avisos, sólo sistema, apagado |
| Gestos del botón | `double_tap_as_button_press`, `disable_triple_click` | 🔁 | Se generaliza: cada gesto se asigna a un comando |
| | `serial_enabled`, `is_managed` | ➖ | Meshtastic los movió a Seguridad (§8) |

**Anuncio del nodo.** Es lo que permite descubrir equipos en la malla. Lleva id, nombres, rol, versión,
clave pública y qué ofrece. El intervalo depende del medio, porque LoRa tiene muy poco tiempo de aire:

| Medio | Por defecto | Mínimo |
|---|---|---|
| WiFi | mDNS, continuo | — |
| ESP-NOW | 60 s | 10 s |
| LoRa | 3 h (igual que Meshtastic) | 1 h (igual que Meshtastic) |

También se anuncia al arrancar y cuando otro nodo lo pide, con demora al azar para no pisarse. Cada
equipo guarda una lista de nodos: última vez visto, señal, saltos y si la clave está verificada.

## 3. Hora y red

| Opción nuestra | Meshtastic | | Notas |
|---|---|:-:|---|
| WiFi | `wifi_enabled`, `wifi_ssid`, `wifi_psk` | 🔁 | Varias redes guardadas, por prioridad |
| Potencia de WiFi | — | cámara | `tx_power_dbm`, de 8 a 20 dBm. Bajarla evita cortes con fuentes de 5 V flojas |
| Nombre en la red | — | cámara | `hostname`, para entrar por `http://nombre.local` |
| **Servidor NTP** | `ntp_server` | 🔁 | Hasta 3. Por defecto `pool.ntp.org` |
| Fuente de hora | — | nuevo | NTP, GPS, red celular o malla. La web muestra cuál se usó |
| IP fija | `address_mode`, `ip`, `gateway`, `subnet`, `dns` | ✅ | |
| IPv6 | `ipv6_enabled` | ✅ | Matter lo necesita |
| Log remoto | `rsyslog_server` | ✅ | Ver §9 |
| Orígenes web permitidos | `web_allowed_origin` | ✅ | Vacío por defecto |
| Ethernet | `eth_enabled` | ➖ | Módulo futuro |
| Malla por UDP | `enabled_protocols` | ➖ | En WiFi se usan la API, Matter o MQTT |

Mientras no hay hora válida, los registros usan el tiempo desde el arranque y quedan marcados así.

## 4. Posición

| Opción nuestra | Meshtastic | | Notas |
|---|---|:-:|---|
| Modo del GPS | `gps_mode`, `gps_enabled` | ✅ | Apagado, encendido, no presente |
| Frecuencia de lectura | `gps_update_interval`, `gps_attempt_time` | ✅ | 2 min, como Meshtastic |
| **Intervalo de envío** | `position_broadcast_secs` | ✅ | 1 h, como Meshtastic |
| **Envío inteligente** | `position_broadcast_smart_enabled`, `broadcast_smart_minimum_distance`, `broadcast_smart_minimum_interval_secs` | ✅ | Envía al moverse cierta distancia, con un tiempo mínimo entre envíos |
| Posición fija | `fixed_position` | ✅ | Para equipos instalados, no necesita GPS |
| Datos incluidos | `position_flags` | ✅ | Altitud, velocidad, rumbo, satélites, precisión |
| Precisión compartida | `position_precision` | ✅ | **Por canal**: exacta en uno privado, aproximada en uno abierto |
| Pines | `rx_gpio`, `tx_gpio`, `gps_en_gpio` | 🔁 | Los define la placa |

## 5. Energía

| Opción nuestra | Meshtastic | | Notas |
|---|---|:-:|---|
| **Modo de ahorro** | `is_power_saving` | 🔁 | `siempre encendido`, `sueño liviano`, `sueño profundo` |
| Apagar sin alimentación externa | `on_battery_shutdown_after_secs` | ✅ | |
| Espera antes de apagar BLE | `wait_bluetooth_secs` | ✅ | 60 s |
| Sueño liviano y profundo | `ls_secs`, `sds_secs` | ✅ | |
| Tiempo mínimo despierto | `min_wake_secs` | ✅ | |
| Calibración de batería | `adc_multiplier_override`, `ocv` | ✅ | |
| Medidor INA por I2C | `device_battery_ina_address` | ✅ | |
| Diagnóstico de consumo | `powermon_enables` | 🔁 | Va como nivel de log |

En sueño profundo no hay web ni API. Para no dejar un equipo inaccesible, el botón o un arranque en
frío siempre abren una ventana de configuración de 5 minutos.

## 6. Pantalla

| Opción nuestra | Meshtastic | | Notas |
|---|---|:-:|---|
| Tiempo encendida | `screen_on_secs`, `screen_timeout` | ✅ | 60 s con batería, 10 min enchufada |
| **Brillo** | `screen_brightness` | ✅ | 1 a 100 % |
| **Atenuar antes de apagar** | — | nuevo | Baja al 10 % a los 30 s, después apaga |
| **Horario nocturno** | — | nuevo | Otro brillo, o apagada, entre dos horas |
| Protección contra quemado | — | nuevo | Corre la imagen unos píxeles cada tanto |
| Rotación de páginas | `auto_screen_carousel_secs` | ✅ | Apagada |
| **Reloj de 12 o 24 h** | `use_12h_clock` | ✅ | 24 h |
| Reloj analógico | `is_clockface_analog` | ✅ | |
| **Unidades** | `units` | ✅ | Métrico o imperial |
| Temperatura | `environment_display_fahrenheit` | ✅ | °C. Siempre se guarda en °C |
| Girar la imagen | `flip_screen` | ✅ | |
| Controlador | `oled` | ✅ | Automático, SSD1306, SH1106, SH1107 |
| Estilo | `displaymode`, `heading_bold`, `theme`, `screen_rgb_color` | ✅ | |
| Despertar | `wake_on_tap_or_motion` | ✅ | Botón, mensaje, aviso o movimiento |
| Nombre largo o corto | `use_long_node_name` | ✅ | |
| Formato de coordenadas | `gps_format` | ✅ | Decimal o grados, minutos y segundos |
| Idioma | `language` | ✅ | Español e inglés |
| Bloqueo con PIN | `screen_lock`, `settings_lock`, `pin_code` | ✅ | Oculta ajustes y códigos |
| Avisos en pantalla | `alert_enabled`, `banner_enabled`, `ring_tone_id` | ✅ | |
| Brújula y radar | `compass_north_top`, `compass_orientation`, `compass_mode`, `bearings_view_radar`, `radar_favorites_only` | ➖ | Después, si un proyecto lo pide |
| Chat y mapa | `enable_message_bubbles`, `node_filter`, `node_highlight`, `map_data` | ➖ | Es de su interfaz táctil |
| Teclado y táctil | `keyboard_backlight`, `calibration_data` | ➖ | Sin ese hardware |

## 7. Bluetooth y LoRa

| Opción nuestra | Meshtastic | | Notas |
|---|---|:-:|---|
| BLE | `bluetooth.enabled` | 🔁 | Apagado, sólo para configurar, siempre |
| **Emparejamiento** | `mode` | ✅ | **PIN al azar**, **PIN fijo** o **sin PIN** |
| PIN fijo | `fixed_pin` | 🔁 | Distinto en cada equipo, generado al primer arranque |
| Región | `region` | ✅ | Obligatoria: sin región no transmite. Fija banda y potencia legal |
| Preset | `use_preset`, `modem_preset` | ✅ | |
| Ajuste manual | `bandwidth`, `spread_factor`, `coding_rate`, `channel_num`, `frequency_offset`, `override_frequency` | ✅ | En "avanzado" |
| Saltos | `hop_limit` | ✅ | 3, máximo 7, como Meshtastic |
| Transmisión y potencia | `tx_enabled`, `tx_power` | ✅ | Permite cambiar la antena sin riesgo |
| Ganancia de recepción | `sx126x_rx_boosted_gain`, `fem_lna_mode` | ✅ | |
| Ignorar nodos | `ignore_incoming` | ✅ | |
| No reenviar a internet | `ignore_mqtt`, `config_ok_to_mqtt` | ✅ | |
| Límite de tiempo de aire | `override_duty_cycle` | 🔁 | Se muestra el uso; no se puede saltear desde la web |
| Hardware ajeno | `pa_fan_disabled`, `serial_hal_only`, `transparent_mode` | ➖ | |

**PIN al azar** necesita pantalla. En un C3 sin pantalla se usa el PIN fijo propio del equipo, que sale
por el puerto serie. **Sin PIN** sólo permite leer el nombre y el estado: cambiar algo exige un token.

## 8. Canales y claves

Detalle del diseño en [PLAN.md §6](PLAN.md#6-seguridad).

| Opción nuestra | Meshtastic | | Notas |
|---|---|:-:|---|
| Canales | `index`, `role` | ✅ | Hasta 8: uno principal y el resto secundarios |
| Nombre | `name`, `id` | ✅ | |
| **Abierto o cifrado** | `psk` | 🔁 | `abierto` o `privado` con clave de 256 bits. Sin claves "por defecto" conocidas por todos |
| Autenticación | `use_aead` | 🔁 | Siempre activa. En Meshtastic es opcional |
| Puente con MQTT | `uplink_enabled`, `downlink_enabled` | ✅ | Apagados |
| Silenciar | `is_muted` | ✅ | |
| Medios | — | nuevo | Por LoRa, ESP-NOW o ambos |
| **Clave pública y privada** | `public_key`, `private_key` | ✅ | Se generan al primer arranque |
| Administradores | `admin_key` | ✅ | Hasta 3 claves públicas |
| Equipo administrado | `is_managed` | ✅ | Sólo se configura a distancia. Exige una clave de administrador probada |
| Firma de mensajes | `packet_signature_policy` | 🔁 | `equilibrada` o `estricta` |
| Consola serie | `serial_enabled` | ✅ | |
| Log por serie y BLE | `debug_log_api_enabled` | ✅ | |
| Canal de administración viejo | `admin_channel_enabled` | ➖ | Meshtastic mismo lo marca como inseguro |

## 9. Logs

| Destino | Por defecto | Notas |
|---|---|---|
| Memoria | Sí | Últimas líneas, en vivo en la web |
| Puerto serie | Sí | |
| Flash | Sólo avisos y errores | Agrupados, para no gastarla. Sobreviven a un reinicio |
| SD | Si hay | Un archivo por día, con borrado de los viejos |
| Syslog | No | A un servidor propio, equivale a `rsyslog_server` |
| BLE | No | Con sesión autenticada |

- Nivel por módulo, que se cambia sin reiniciar.
- **Un secreto no se puede imprimir**: su tipo en Rust muestra `***`.
- Los mensajes repetidos se agrupan.
- **Registro de auditoría** aparte: ingresos, tokens creados o revocados, cambios de configuración,
  comandos remotos y restauraciones.
- **Las últimas líneas sobreviven a una falla**, sin SD: se copian en memoria RTC, 6 KB en la cámara. Se
  leen en la web junto al motivo del reinicio. No sobreviven a un corte de energía.
- El volcado de la falla se descarga desde la web y, si hay SD, se archiva ahí.

## 10. Módulos

| Módulo nuestro | Meshtastic | | Qué incluye |
|---|---|:-:|---|
| **MQTT** | `mqtt` | ✅ | Apagado por defecto, con discovery de Home Assistant opcional. `address`, `username`, `password`, `root`, `tls_enabled`, `encryption_enabled` |
| **Serie** | `serial` | ✅ | `rxd`, `txd`, `baud`, `timeout`, `echo`, `mode`, `override_console_serial_port`. Modos: texto, JSON, NMEA, Modbus y log |
| **Notificación externa** | `external_notification` | ✅ | LED, vibrador y buzzer: `output`, `output_vibra`, `output_buzzer`, `active`, `output_ms`, `nag_timeout`, `use_pwm`, `use_i2s_as_buzzer` |
| **Telemetría** | `telemetry` | ✅ | Cuatro grupos, cada uno con activación, intervalo y página en pantalla. Ver abajo |
| **Sensor de detección** | `detection_sensor` | ✅ | `monitor_pin`, `detection_trigger_type`, `use_pullup`, `minimum_broadcast_secs`, `state_broadcast_secs`, `send_bell`. Aparece en Google Home como contacto o presencia |
| **Beacon** | `mesh_beacon` | 🔁 | `broadcast_message`, `broadcast_interval_secs`, `broadcast_targets`, `flags`. Ver abajo |
| Vecinos | `neighbor_info` | ✅ | `update_interval`, `transmit_over_lora`. Para dibujar la malla |
| Guardar y reenviar | `store_forward` | ✅ | `records`, `history_return_max`, `history_return_window`, `is_server`, `heartbeat` |
| Pines remotos | `remote_hardware` | 🔁 | `available_pins`. Sólo pines declarados, sin el equivalente a `allow_undefined_pin_access` |
| Control de tráfico | `traffic_management` | ✅ | `rate_limit_window_secs`, `rate_limit_max_packets`, `unknown_packet_threshold`, `position_min_interval_secs`, `nodeinfo_direct_response_max_hops` |
| Mensajes predefinidos | `canned_message` | 🔁 | Desde el botón o un encoder: `rotary1_enabled`, `updown1_enabled`, `inputbroker_pin_a`, `inputbroker_pin_b`, `inputbroker_pin_press`, `inputbroker_event_cw`, `inputbroker_event_ccw`, `inputbroker_event_press`, `allow_input_source` |
| Luz ambiente | `ambient_lighting` | ✅ | `led_state`, `current`, `red`, `green`, `blue`. Es una luz más en Google Home |
| Mensaje de estado | `statusmessage` | ✅ | `node_status` |
| Prueba de enlace | `range_test` | 🔁 | `sender`, `save`, `clear_on_reboot`. Meshtastic lo retiró en la 2.8. Se hace con la idea de tu `ping`, que mide ida y vuelta |
| Mapa público | `map_reporting_enabled`, `map_report_settings` | ➖ | `publish_interval_secs`, `should_report_location`. Publica la ubicación |
| Proxy por el teléfono | `proxy_to_client_enabled` | ➖ | Necesita una app propia |
| JSON por MQTT | `json_enabled` | ➖ | Meshtastic lo retiró. Nuestro MQTT ya usa JSON |
| Contador de personas | `paxcounter` | ➖ | `paxcounter_update_interval`, `wifi_threshold`, `ble_threshold`. Rastrea teléfonos ajenos |
| Audio | `audio` | ➖ | `codec2_enabled`, `ptt_pin`, `bitrate`, `i2s_ws`, `i2s_sd`, `i2s_din`, `i2s_sck`. Otro proyecto |
| TAK | `tak` | ➖ | `team`. Uso táctico y militar |

**Avisos por eventos.** En Meshtastic los disparadores son fijos: `alert_message`, `alert_message_vibra`,
`alert_message_buzzer`, `alert_bell`, `alert_bell_vibra` y `alert_bell_buzzer`. Acá cualquier evento
puede disparar cualquier salida: "si se abre la puerta, dos pitidos".

**Telemetría**

| Grupo | Opciones de Meshtastic | Ejemplos |
|---|---|---|
| Equipo | `device_telemetry_enabled`, `device_update_interval` | Batería, señal, memoria, uso del aire |
| Ambiente | `environment_measurement_enabled`, `environment_update_interval`, `environment_screen_enabled` | BME280, SHT |
| Aire | `air_quality_enabled`, `air_quality_interval`, `air_quality_screen_enabled` | Partículas, CO₂ |
| Energía | `power_measurement_enabled`, `power_update_interval`, `power_screen_enabled` | INA219, INA260 |
| Salud | `health_measurement_enabled`, `health_update_interval`, `health_screen_enabled` | ➖ Fuera de alcance |

**Beacon.** Es un mensaje periódico que invita a sumarse a la malla. El de Meshtastic puede ofrecer un
canal, región y ajuste de radio (`broadcast_offer_channel`, `broadcast_offer_region`,
`broadcast_offer_preset`, `broadcast_offer_frequency_slot`; por destino, `preset`, `channel_index` y
`frequency_slot`), con un mínimo de una hora. Se mantiene, con un cambio: **el beacon nunca lleva la
clave de un canal privado**. El nodo nuevo pide entrar, vos lo aprobás desde la web y recién ahí la
recibe, cifrada para él.

## 11. Cámara

Todas las opciones de `prusa-mini-esp32cam`, con sus rangos y valores por defecto. **Se adoptan todas.**

**Imagen**

| Opción | Clave | Rango | Por defecto |
|---|---|---|---|
| Sensor detectado | `sensor` | Sólo lectura | — |
| Resolución | `resolution` | 320×240 a 2048×1536, según el sensor | 800×600 |
| Calidad de foto | `jpeg_quality` | 10 (mejor) a 63 | 12 |
| Calidad en vivo | `live_jpeg_quality` | 10 a 63 | 30 |
| Rotación | `rotation` | 0, 90, 180, 270° | 0° |
| Espejo y volteo | `hmirror`, `vflip` | sí / no | no |

**Encuadre**

| Opción | Clave | Rango | Por defecto |
|---|---|---|---|
| **Zoom** | `zoom_pct` | 100 a 400 %, con tope según sensor y resolución | 100 % |
| **Posición horizontal y vertical** | `pan_x`, `pan_y` | −100 a 100 % | 0, centrado |

**Ajustes**

| Opción | Clave | Rango | Por defecto |
|---|---|---|---|
| Brillo, contraste, saturación | `brightness`, `contrast`, `saturation` | −2 a 2 | 0 |
| Nitidez | `sharpness` | −3 a 3 · OV3660 y OV5640 | 0 |
| Reducción de ruido | `denoise` | 0 a 8 · OV3660 y OV5640 | 0 |
| Corrección de lente | `lens_correction` | sí / no | sí |

**Exposición, ganancia y color**

| Opción | Clave | Rango | Por defecto |
|---|---|---|---|
| Exposición automática | `auto_exposure` | sí / no | sí |
| Exposición nocturna | `aec_dsp` | sí / no | sí |
| Nivel de exposición | `ae_level` | −2 a 2 | 0 |
| Exposición manual | `manual_exposure` | 0 a 1200 | 300 |
| Ganancia automática | `auto_gain` | sí / no | sí |
| Tope de ganancia | `gain_ceiling` | 2× a 128× | 32× |
| Ganancia manual | `manual_gain` | 0 a 30 | 0 |
| Balance de blancos automático | `auto_white_balance` | sí / no | sí |
| Balance fijo | `wb_mode` | Auto, sol, nublado, oficina, hogar | Auto |

**Luz y flash**

| Opción | Clave | Rango | Por defecto |
|---|---|---|---|
| Intensidad | `flash_duty_pct` | 0 a 100 % | 80 % |
| Flash al sacar la foto | `flash_on_capture` | sí / no | no |
| Anticipación | `flash_lead_ms` | 0 a 2000 ms | 200 ms |

Zoom, posición e intensidad se aplican al instante, para ajustar mirando el video. La web muestra sólo
lo que el sensor detectado soporta. Siempre activas, sin opción: corrección de píxeles defectuosos y gamma.

**Lo que se agrega**

| Opción | Notas |
|---|---|
| Intervalo de captura | En la cámara lo fijaba PrusaConnect; acá es una opción propia |
| **Encuadres guardados** | "Cama", "Boquilla": se eligen desde la web o la API |
| Marcar la zona sobre la imagen | Dibujar un recuadro, en vez de mover tres controles |
| Perfiles de día y de noche | Por horario |
| Efectos (gris, sepia) | El driver los soporta y la cámara no los mostraba |
| Enfoque automático | Sólo OV5640 con motor. El driver ya trae soporte; falta probarlo |

## 12. Tarjeta SD y timelapse

| Opción | Clave | Rango | Por defecto |
|---|---|---|---|
| Logs en la tarjeta | `log_to_sd` | sí / no | sí, 14 días |
| Timelapse | `timelapse` | Apagado, siempre, mientras se cumple una condición | Apagado |
| Intervalo | `timelapse_interval_s` | 10 a 3600 s | 60 s |

"Sólo mientras imprime" se generaliza: **mientras cualquier entidad tenga cierto valor**. Se mantiene el
explorador de archivos, con listados por páginas: armar la lista entera agotaba la RAM.

## 13. Prusa

Va en un crate aparte, `prusa`, no en la base. Es la prueba de que un proyecto suma lo suyo sin tocar
el núcleo.

| Servicio | Claves |
|---|---|
| PrusaConnect | `token`, `fingerprint`, `hostname` |
| PrusaLink | `host`, `user`, `password`, `upload_only_while_printing` |

Del MQTT de la cámara se conservan `uri`, `user`, `password`, `publish_images` y el estado `connected`.

## 14. Matter

| Opción | Notas |
|---|---|
| Activar | Sí, si el módulo está incluido |
| Entidades visibles | Cuáles se muestran en Google Home. Las riesgosas, como un portón, empiezan ocultas |
| Código para agregar | QR y número. En la web, y en la pantalla si hay |
| Volver a abrir el emparejamiento | Por 15 minutos, desde la web o el botón |
| Vínculos | Lista de sistemas conectados, con opción de quitarlos |
| ID de fabricante y de producto | De prueba. Se fijan al compilar |

## 15. Configuración propia de la base

Web y usuarios, tokens, datos móviles, OTA y backup están en [PLAN.md](PLAN.md).
