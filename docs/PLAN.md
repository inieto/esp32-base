# Plan: base modular para ESP32 en Rust

Estado: **en curso** · fase 0 · 2026-12-27

Todas las opciones, una por una, de Meshtastic y de la cámara: [CONFIGURACION.md](CONFIGURACION.md).
Siglas y términos: [GLOSARIO.md](GLOSARIO.md).

Una base común para mis proyectos ESP32, desde un C3 Super Mini hasta un S3. Arquitectura
hexagonal, módulos que se activan por proyecto y una única descripción de "qué sabe hacer este
dispositivo", de la que salen la web, la API, Google Home y las herramientas para una IA.

## 1. Decisiones principales

| # | Decisión | Por qué |
|---|---|---|
| D1 | **Rust con ESP-IDF** (`esp-idf-svc`, `std`), ESP-IDF **v5.5.5** | Trae resuelto lo que pediste: HTTP, BLE, ESP-NOW, MQTT, OTA, NVS, PPP y la cámara. Es la versión que ya tenés instalada y la que su CI compila para ESP32, C3 y S3 |
| D2 | **El núcleo es `no_std` + `alloc`** y no conoce ESP-IDF | Se testea en la Mac, y permite sumar después un adaptador `esp-hal` sin reescribir la lógica |
| D3 | **Crates versionados + plantilla chica**, no un repo para copiar | Un arreglo en la base llega a todos los proyectos subiendo la versión. Una copia no recibe los arreglos |
| D4 | **Matter primero; MQTT con Home Assistant, opcional** (decidido el 2026-12-27) | En casa hay Google Home y no hay Home Assistant. Matter conecta directo, sin suscripción ni una computadora prendida. Contra: pesa, y su API en Rust todavía cambia |
| D5 | **C3 con 4 MB es el piso** | Si no entra en el C3, es un módulo opcional |
| D6 | Licencia **MIT o Apache-2.0** | Permite usarla en cualquier proyecto. Obliga a no copiar código GPL (ver §9) |

### Por qué no `esp-hal`

`esp-hal` (1.3.0) es la opción oficial de Espressif y genera binarios más chicos. Hoy no conviene
como base: `esp-radio`, que da WiFi, BLE y ESP-NOW, está en `1.0.0-rc.0`; y no encontré un driver
maduro para la cámara del ESP32 clásico.

El costo de D1: las crates `esp-idf-*` las mantiene la comunidad, no Espressif, y no tienen pruebas
sobre hardware. D2 es la salida si eso se vuelve un problema.

## 2. Qué se toma de cada referencia

| Origen | Se toma |
|---|---|
| **prusa-mini-esp32cam** | **Todo el track de cámara: opciones, encuadre en el sensor, video en vivo, SD y timelapse.** Hexagonal, un dueño por recurso, `FramePool`, AP de rescate, OTA con rollback, login PBKDF2, token hasheado, discovery de HA, log en RAM, coredump, ADRs |
| **Un proyecto propio con C3 y CC1101** | Control por BLE |
| **lora** (Heltec V3) | Datos del SX1262: TCXO de 1.8 V, DIO2 como switch de RF, Vext en GPIO36, banda 902–928 MHz |
| **Meshtastic** | Identidad del nodo, anuncio periódico, canales, claves pública y privada, límite de saltos, y casi toda su configuración de equipo y de módulos |
| **ESPHome / Home Assistant** | Entidades tipadas y un solo mensaje de discovery por dispositivo |

Dos cosas del repo de la cámara cambian acá:

- **La API vivía en dos lugares** (`web_server.cpp` y `mock_server.py`) que había que sincronizar a
  mano. Ahora un simulador ejecuta el mismo núcleo en la Mac.
- **La clave de WiFi no está cifrada hoy.** La API no la devuelve, pero está en texto plano en la
  flash: con un cable USB se puede leer. Ver §6.

## 3. Arquitectura

```
        web        API REST      BLE       MQTT/HA     Matter      MCP (IA)
         └────────────┴───────────┴───┬───────┴───────────┴───────────┘
                                      ▼   puertos de entrada
        ┌───────────────────────────────────────────────────────────┐
        │  core (no_std, sin ESP-IDF)                               │
        │  dominio:   identidad, entidades, comandos, permisos      │
        │  casos:     configurar, autenticar, actualizar, rutear    │
        │  protocolo: sobre de mensajes, discovery HA, NMEA         │
        └─────────────────────────────┬─────────────────────────────┘
                                      ▼   puertos de salida
         ┌────────────┬───────────┬───┴───────┬───────────┬───────────┐
     ESP-IDF        cámara      LoRa       ESP-NOW     GNSS      módem 4G
     (flash, WiFi)  o el simulador en la Mac para cualquiera de ellos
```

### 3.1 La pieza central: entidades y comandos

Cada módulo **declara** lo que ofrece una sola vez, y todas las interfaces se generan de ahí:

```rust
pub trait Module {
    /// Id, entidades, comandos, configuración y recursos de hardware que necesita.
    fn manifest(&self) -> &'static Manifest;
    /// Reacciona a un evento y deja los efectos en `cx`. Nunca bloquea.
    fn on_event(&mut self, event: &Event, cx: &mut Context);
}
```

Ejemplo: el módulo GPS declara `latitude`, `longitude` y `satellites`. Sin tocar nada más,
aparecen en la web, en `GET /api/v1/entities`, en MQTT y como dato consultable por una IA. Las que tienen un tipo Matter
equivalente aparecen también en Google Home (§7).

Los módulos no hacen entrada/salida: reciben un evento y devuelven acciones. Eso los hace testeables
sin hardware y evita que un módulo lento trabe a los demás.

### 3.2 Puertos

Chicos y separados, para que cada adaptador implemente sólo lo que usa:

`Clock` · `Random` · `ConfigStore` · `SecretVault` · `Link` (mensajes cortos: ESP-NOW, LoRa) · `Display` ·
`Uplink` (salida a internet: WiFi, 4G) · `Camera` · `Gnss` · `FirmwareSlots` · `SystemControl`

### 3.3 SOLID, en concreto

| Principio | Regla en este repo |
|---|---|
| Responsabilidad única | Un módulo, un crate. Una tarea es dueña de cada periférico |
| Abierto/cerrado | Un módulo nuevo es un crate más una línea en el `main`; el núcleo no se toca |
| Sustitución | Cada puerto tiene una batería de tests que corren igual el adaptador falso y el real |
| Segregación | Los puertos de arriba, en lugar de un `Hal` gigante |
| Inversión | `core` no depende de nadie; sólo `firmware/main.rs` conoce las piezas concretas |

### 3.4 Concurrencia

Los módulos livianos comparten una tarea. Sólo tienen hilo propio los que bloquean: servidor HTTP,
cámara y conexiones TLS. En el C3 cada hilo cuesta varios KB de una RAM que ya comparten WiFi y BLE.

## 4. Módulos

| Módulo | ESP32-CAM | C3 | S3 | Fase | Notas |
|---|:-:|:-:|:-:|:-:|---|
| Núcleo: identidad, configuración, hora, logs, reset de fábrica | ✅ | ✅ | ✅ | 1 | Siempre presente |
| WiFi + AP de rescate + mDNS | ✅ | ✅ | ✅ | 1 | |
| Web + API + tokens | ✅ | ✅ | ✅ | 2 | |
| OTA con rollback | ✅ | ✅ | ✅ | 2 | |
| Backup y restauración | ✅ | ✅ | ✅ | 2 | §6 |
| BLE: configuración y consola | ✅ | ✅ | ✅ | 3 | |
| **Matter (Google Home)** | ⚠️ | ⚠️ | ⚠️ | 3 | **Se mide en la fase 1.** `rs-matter` pide unos 60 KB de RAM fija y 20 KB de pila, además de lo demás |
| **Pantalla** | ⚠️ | ✅ | ✅ | 4 | §4.1 |
| Sensor de detección, notificación externa, telemetría, serie | ⚠️ | ✅ | ✅ | 4 | Según los pines libres |
| ESP-NOW | ✅ | ✅ | ✅ | 5 | |
| LoRa (SX1262) | ⚠️ | ✅ | ✅ | 5 | El ESP32-CAM casi no tiene pines libres |
| Canales, claves, beacon, vecinos, guardar y reenviar | ✅ | ✅ | ✅ | 5 | §6. Iguales para ESP-NOW y LoRa |
| GPS y posición | ⚠️ | ✅ | ✅ | 6 | NMEA por UART |
| Datos móviles | ⚠️ | ✅ | ✅ | 6 | PPP por UART |
| MQTT, con Home Assistant opcional | ✅ | ✅ | ✅ | 6 | Es la salida de datos por 4G |
| Ahorro de energía | ⚠️ | ✅ | ✅ | 6 | |
| **Cámara** | ✅ | ❌ | ✅ | 7 | §4.2. Necesita PSRAM. El driver no soporta el C3 |
| Tarjeta SD y timelapse | ✅ | ⚠️ | ✅ | 7 | En el C3, por SPI y sin timelapse |
| MCP para IA | ✅ | ✅ | ✅ | 8 | |

✅ viable · ⚠️ con restricciones o a medir · ❌ imposible por hardware

**Dos niveles de activación:**
1. **Al compilar** (*features* de Cargo): lo que no se incluye no ocupa flash ni RAM.
2. **En ejecución** (configuración): prender o apagar lo que sí está compilado.

**Placas.** Cada una es un archivo con sus pines, memoria y capacidades. Si dos módulos piden el
mismo pin, o se pide cámara en un C3, **falla la compilación** con un mensaje claro. Se empieza con
las tres que ya tenés: C3 Super Mini, ESP32-CAM AI Thinker y Heltec V3.

### 4.1 Pantalla

Primer objetivo: la OLED de 128×64 de la Heltec V3 (I2C, SDA 17, SCL 18, reset 21, alimentación por
Vext en GPIO36). Usa las crates `ssd1306` y `embedded-graphics`, detrás del puerto `Display`, para
sumar después otras OLED, TFT o tinta electrónica.

**Páginas:** inicio (nombre, hora, señal, batería), red con un QR a la web del equipo, nodos, telemetría, GPS y logs. Cada
módulo suma la suya **desde sus entidades**, sin código de dibujo. PIN de emparejamiento, avisos y
progreso de una actualización pasan por delante de todo.

**Botón:** corto cambia de página, largo ejecuta la acción de esa página.

**Brillo:** encendida → atenuada → apagada, con tiempos configurables y horario nocturno. En esta OLED
el brillo se controla por contraste, que no baja de forma pareja: el rango útil hay que ajustarlo
mirando la placa. Apagarla del todo corta Vext, que puede alimentar otras cosas conectadas ahí.

La pantalla nunca muestra claves ni tokens, salvo el PIN mientras se empareja.

### 4.2 Cámara

Se lleva a Rust el track completo de `prusa-mini-esp32cam`, con todas sus opciones. El driver sigue
siendo `esp32-camera` de Espressif, en C, usado desde Rust detrás del puerto `Camera`.

**Qué hace el hardware.** El ESP32 y el S3 no tienen compresor JPEG ni escalador: ese trabajo lo hace
**el sensor**, y por eso no cuesta procesador.

| Tarea | Quién la hace |
|---|---|
| Comprimir a JPEG, con calidad distinta para foto y video | Sensor |
| **Recortar y escalar (zoom)** | Sensor |
| Brillo, contraste, exposición, nitidez, ruido, espejo | Sensor |
| Pasar la imagen a memoria | DMA: I2S en el ESP32, LCD_CAM en el S3 |
| Cifrado TLS y contraseñas | Aceleradores AES, SHA y RSA del chip, también en el C3 |
| Intensidad de la luz | PWM por hardware |

Consecuencia: el módulo acepta sólo sensores con JPEG propio, como OV2640, OV3660 y OV5640. Con un
GC0308 u OV7670 habría que comprimir por software.

**Encuadre.** El sensor lee sólo la zona elegida y la escala al tamaño de salida. Así el zoom usa
píxeles reales, sin agrandar los ya capturados, y vale igual para foto, video y timelapse. Recortar en
el ESP32 costaría cerca de 1 MB de RAM y 1 a 2 s por cuadro, con pérdida de calidad. Nunca se agranda
la imagen, así que el tope depende de la resolución:

| Salida | OV2640 | OV3660 |
|---|---|---|
| 640×480 | 2,5× | 3,2× |
| 800×600 | 2× | 2,56× |
| 1024×768 | 1,56× | 2× |
| 1600×1200 | 1× | 1,28× |

El cálculo respeta rotación y espejo: "derecha" siempre mueve a la derecha. Es código puro y se porta
con sus tests. **Probado en placa sólo con el OV3660, hasta 2,25×**; en el OV2640 está hecho sin probar,
y el OV5640 no tiene zoom todavía.

**Captura y video.** Se conservan las soluciones que costó encontrar:

- `FramePool`: cada imagen se copia y se comparte por referencias. El driver recupera su memoria enseguida.
- Un solo dueño de la cámara. Los cambios se piden y se aplican antes de la próxima captura.
- Buffer JPEG explícito por resolución: el del driver se desbordaba con el OV3660.
- Al cambiar calidad o prender el flash se descartan los cuadros viejos.
- Video MJPEG para un espectador, a 4 cuadros por segundo como máximo y usando hasta la mitad del
  enlace, para no trabar la web.
- La rotación va como dato EXIF: la imagen no se gira. Un programa que ignore EXIF la verá sin rotar.

Se usa desde la web del equipo y la API. **Google Home no muestra cámaras Matter**: no figuran entre los
tipos que soporta. Con Home Assistant sí aparece, con luz, botón de foto, zoom y encuadres guardados.

### 4.3 Detalles que condicionan el diseño

- **Una sola sesión TLS a la vez** en equipos sin PSRAM, como el C3. En la cámara ya hubo que limitarlo
  por falta de RAM. MQTT con TLS y una subida por HTTPS se turnan.

- **ESP-NOW y WiFi comparten canal.** Un nodo sin WiFi tiene que buscar el canal del gateway y
  volver a buscarlo si el router lo cambia. Va resuelto en el módulo, no en cada proyecto.
- **ESP-NOW cifra en el chip con pocos nodos** (ESP-IDF 5.5.5: 20 en total, 7
  cifrados por defecto y 17 como máximo). Por eso el cifrado va en el mensaje, igual para ESP-NOW y LoRa.
- **GPRS:** conviene un módem **LTE Cat-1 A76xx** y no un SIM800L, que es sólo 2G. No pude confirmar
  una fecha de apagado de 2G en Argentina, pero atarse a 2G en un diseño nuevo es un riesgo evitable.
  Para A76xx hay un ejemplo en las crates `esp-idf-*`, aunque depende de un fork.
- **C3 con LoRa + GPS + 4G a la vez** usa sus dos UART y casi todos los pines. Posible, sin margen.
- **LoRa:** la crate `lora-phy` publicada es de 2024, pero el repo tiene arreglos del SX1262 de este
  mes. Se fija un commit.
- **S3 sin PSRAM:** la Heltec V3 sirve para LoRa, no para cámara.

## 5. Identidad: cada dispositivo tiene nombre

| Campo | Ejemplo | Uso |
|---|---|---|
| `node_id` | `!a1b2c3d4` | Derivado de la **clave pública** del equipo. Es la clave en MQTT, HA y la malla |
| `long_name` | `Sensor del patio` | Hasta 24 bytes, editable |
| `short_name` | `PATI` | Hasta 4 caracteres, para OLED y LoRa |
| `hostname` | `sensor-del-patio.local` | Derivado del nombre |

Como en Meshtastic, sale andando con un nombre por defecto (`Base c3d4`). Renombrar no rompe las
automatizaciones, porque se apoyan en `node_id`.

El `node_id` sale de la clave pública y no de la MAC para que **una placa rota se pueda reemplazar**:
se restaura el backup en otra y la malla y MQTT la siguen viendo como la misma. Al ser un id
corto, no prueba identidad por sí solo; la confianza se apoya en la clave completa.

Cada equipo se anuncia por la malla a intervalos configurables, y así se descubren entre sí.

## 6. Seguridad

### Clave de WiFi y otros secretos

Puerto `SecretVault`, con el nivel visible en la web para que nadie suponga más de lo que hay:

| Nivel | Chips | Protege contra lectura por USB | Costo |
|---|---|---|---|
| **Básico** | Todos | No | Ninguno. La API nunca devuelve secretos |
| **Cifrado (HMAC)** | C3, S3 | En parte: copiar la flash ya no alcanza. Alguien con la placa en la mano y capaz de grabarle su propio firmware todavía podría descifrarla | Graba **un bloque de eFuse, irreversible**. La placa se puede seguir reprogramando |
| **Flash Encryption + Secure Boot** | Todos | Sí, el más fuerte | Irreversible; un error inutiliza la placa. Fuera de alcance |

Propuesta: **Básico por defecto y Cifrado a pedido**, con confirmación explícita. El ESP32 clásico
no tiene el periférico HMAC, así que la ESP32-CAM queda en Básico. Cambiar de nivel obliga a
reconfigurar el equipo.

### Configuración inicial por BLE

Se usa el provisioning de Espressif (`wifi_provisioning`, seguridad 2): la clave de WiFi viaja cifrada
y hay apps oficiales para el celular. La clave de emparejamiento es distinta en cada equipo. En
ESP-IDF 6 ese componente cambia de lugar, así que queda detrás de un puerto.

**Con Matter, el WiFi lo configura la app Google Home**, también por BLE. Para no tener dos sistemas
compitiendo, un equipo nuevo ofrece uno solo: Matter si el módulo está incluido, y si no el de
Espressif. El AP de rescate con la web funciona siempre, y un equipo configurado así puede sumarse
después a Google Home. Eso ya está probado en el C3, sin BLE en la imagen
([mediciones](MEDICIONES.md), sección 8).

Aparte, BLE puede quedar activo como consola, salvo en un C3 con Matter y web: no alcanza la RAM. El emparejamiento se elige: PIN al azar (con pantalla),
PIN fijo propio del equipo, o sin PIN y sólo lectura.

### Canales abiertos y cifrados

Hasta 8 canales, compartidos por LoRa y ESP-NOW:

| | Abierto | Privado |
|---|---|---|
| Quién lee | Cualquiera | Quien tenga la clave de 256 bits |
| Autoría | Firmada por el equipo | Autenticada con la clave del canal |
| **Comandos** | **Nunca se aceptan** | Sólo si el canal los habilita y el emisor está autorizado |

Se comparten con un QR o un enlace, que en los privados contiene la clave y lo advierte. Cambian dos
cosas respecto de Meshtastic: no hay una clave "por defecto" que parece cifrado pero conocen todos, y
la protección contra mensajes alterados está siempre activa.

### Clave pública y privada

Esto lo aporta Meshtastic, no LoRa, que sólo define la radio. Cada equipo genera su par de claves al
primer arranque, y sirve para:

- **Mensajes directos** que sólo lee el destinatario (X25519).
- **Firmar** anuncios y mensajes en canales abiertos (Ed25519). La firma ocupa 64 bytes, mucho para
  LoRa, así que no se usa donde el cifrado ya prueba el origen.
- **Administración remota**: hasta 3 claves públicas autorizadas a configurar el equipo por la malla.

La primera vez que se ve un nodo se recuerda su clave. Si cambia, se avisa. Para estar seguro de quién
es, se comparan los códigos en pantalla o por QR.

La clave privada no sale nunca por la API común. Se puede regenerar, importar o llevar en un backup.

### Backup y restauración

| Tipo | Contenido | Uso |
|---|---|---|
| **Completo, cifrado** | Configuración, canales, claves, WiFi y usuarios | Reemplazar una placa |
| **Sin secretos, legible** | Sólo configuración | Comparar, versionar en git o copiar a otro equipo |
| **Automático, en el equipo** | Última configuración que funcionó | Antes de actualizar o de un cambio grande |

- El backup completo se cifra con un **código de recuperación** que genera el equipo y se muestra una
  sola vez. Es más seguro que una clave elegida a mano y no le exige cálculo pesado a un C3. Sin ese
  código, el backup no se puede abrir.
- Descargarlo exige ingresar de nuevo la contraseña.
- Restaurar muestra primero qué cambia. Si después no hay conexión, vuelve solo a lo anterior.
- Al restaurar se elige **reemplazar** (misma identidad) o **clonar** (identidad nueva). Dos equipos
  con la misma identidad a la vez rompen el cifrado, así que clonar es la opción por defecto.
- Los contadores contra repeticiones no vuelven atrás al restaurar.
- El vínculo con Google Home nunca se clona. Al reemplazar una placa se intentará conservar; hasta
  probarlo, hay que contar con agregarla de nuevo en la app.

Los backups de Meshtastic muestran el problema: guardan la clave privada y la contraseña de MQTT en
texto plano. Nunca se suben a un repo.

### Logs

En memoria, puerto serie, flash, SD, syslog o BLE, con nivel por módulo. Los secretos no se pueden
imprimir, porque su tipo en Rust lo impide. Hay un registro de auditoría aparte para ingresos, tokens,
cambios de configuración y comandos remotos.

### Tokens desde el frontend

- Varios tokens con nombre ("Claude", "Visor de cámara"), cada uno revocable por separado.
- Permisos: `read`, `control`, `admin`. Vencimiento opcional.
- 128 bits del generador de hardware. Se muestra **una sola vez** y se guarda sólo su SHA-256.
- `?token=` en la URL se acepta únicamente con permiso `read`, para visores de cámara.

### Resto

- Sin clave de fábrica: el usuario se crea en los primeros 15 minutos.
- Mensajes ESP-NOW y LoRa cifrados y autenticados, con contador contra repeticiones. Importa: un
  "abrir portón" grabado y reenviado no tiene que funcionar.
- La API local va por HTTP sin cifrar, como hoy: quien esté en la red puede ver un token. HTTPS
  local queda como opción para el S3.
- Ningún secreto en el repo: ni claves, ni códigos de controles remotos, ni backups.

## 7. API, IA y Google Home

### API `/api/v1`

`GET /device` · `GET /entities` · `POST /commands/{id}` · `GET|PUT /settings/{module}` ·
`GET|POST|DELETE /tokens` · `GET /nodes` · `GET|PUT /channels` · `GET /logs` · `POST /backup` ·
`POST /restore` · `GET /events` (tiempo real) · `POST /ota` · `GET /openapi.json`

`openapi.json` se genera de los manifiestos, así que describe **los módulos que tiene ese equipo**.
Con ese archivo y un token, otra IA puede usar el dispositivo sin documentación aparte. El módulo
MCP de la fase 8 expone lo mismo como herramientas nativas. Los comandos riesgosos se marcan
como tales en el manifiesto, para que el cliente pida confirmación.

### Google Home

```
ESP32 con Matter → Google Home Mini (controlador) → app Google Home y voz
```

El Google Home Mini y el Nest Mini figuran en la lista de Google como controladores Matter por WiFi. El
parlante Xiaomi no figura, así que no se cuenta con él para eso.

| Entidad nuestra | En Google Home |
|---|---|
| Luz, enchufe, relé | ✅ Luz o enchufe |
| Sensor de detección | ✅ Contacto o presencia |
| Temperatura y humedad | ✅ |
| Cerradura, cortina | ✅ |
| Portón | ⚠️ Google se contradice: una página lo menciona y la tabla de tipos no |
| Botón, interruptor | ❌ Se puede agregar, pero no usar |
| Cámara, GPS, telemetría, malla | ❌ Se ven en la web del equipo y la API |

**Condiciones**

- Sin certificar, se usa un ID de prueba, sólo para desarrollo. Hay que crear un proyecto en la consola
  de Google Home y agregar cada equipo con una cuenta que sea parte de ese proyecto.
- La red WiFi necesita IPv6.
- Las actualizaciones van por nuestra OTA, no por Google.
- El sello "Works with Google Home" exige certificación. Sólo tiene sentido para vender un producto.

**Si Matter no entra en el C3**, en este orden:

1. Un S3 hace de **puente**: los C3 le hablan por ESP-NOW y él los muestra en Google Home. Hay que
   confirmar que Google acepte un puente sin certificar.
2. Home Assistant por MQTT, y de ahí a Google Home con un puente Matter, con acceso manual o con Nabu
   Casa (pago).

**Home Assistant queda opcional.** Lo que agrega es historial, cámara y automatizaciones más potentes.
Como todo sale de las mismas entidades, se suma sin tocar los demás módulos.

## 8. Estructura del repo

```
crates/
  core/            dominio, casos de uso, puertos, protocolos (no_std)
  modules/         matter, mqtt, display, detection, notify, telemetry, serial, espnow, lora, mesh,
                   gnss, cellular, camera, storage, mcp
  adapters-idf/    implementaciones sobre ESP-IDF
  boards/          pines y capacidades de cada placa
  testkit/         adaptadores falsos y tests de contrato de los puertos
firmware/          main.rs de referencia: arma las piezas
simulator/         el mismo núcleo corriendo en la Mac, con web y API reales
web/               interfaz sin frameworks, generada desde los manifiestos
template/          plantilla de cargo-generate para un proyecto nuevo
docs/              ARCHITECTURE.md, adr/
AGENTS.md          reglas para trabajar con IA en el repo
```

Código, ADRs y commits en inglés, como en `prusa-mini-esp32cam`.

**Pruebas:** núcleo y módulos en la Mac en cada commit; compilación para los tres chips en GitHub
Actions con control de tamaño; prueba manual en placa al cerrar cada fase. El estado de cada módulo
distingue siempre **"compila"** de **"probado en hardware"**.

## 9. Riesgos

| Riesgo | Qué se hace |
|---|---|
| **No entra en 4 MB.** Con OTA hay 1,875 MB por copia. Tu firmware de la cámara ocupa 1,33 MB en C++ y sin BLE | Medir en la fase 1, antes de construir encima. Límite automático en CI |
| **RAM del C3** con WiFi + BLE + TLS. Es un límite real: Meshtastic apaga Bluetooth al activar WiFi | Por defecto, BLE sólo para configurar. La consola BLE permanente se habilita si la fase 1 muestra que entra |
| **Matter no entra en el C3**, o entra sin margen | Se mide primero, en la fase 1. Hay dos salidas previstas en §7 |
| **`rs-matter` todavía cambia** | Versión fija, detrás de un adaptador propio |
| **Google cambia las reglas** para equipos sin certificar | La web y la API nunca dependen de Google |
| **Tiempo de aire en LoRa.** Anuncios, posición, telemetría y beacon compiten por el mismo canal | Presupuesto único por equipo: si se agota, primero se espacia lo menos importante |
| **Perder lo ya resuelto en la cámara** al pasarla a Rust | Se portan primero sus tests, y el firmware en C++ sigue en uso hasta igualarlo |
| **Demasiadas opciones** | Todo tiene un valor por defecto que sirve. La web separa lo básico de lo avanzado |
| **Crates `esp-idf-*` sin respaldo de Espressif** | Versiones fijas; núcleo independiente (D2) |
| **Código GPL.** Meshtastic es GPL-3.0; los estilos e íconos de la cámara derivan de Prusa | De Meshtastic, ideas y no código. Web con estilos nuevos |
| **Dependencias de terceros** | `repo-security-report` antes de adoptar cada una, según tu KB |
| **Querer todo a la vez** | Cada fase deja algo usable; no se abre la siguiente sin probar en placa |

## 10. Fases

**Fase 0 — Preparación.** Instalar Rust para ESP32, revisar la seguridad de
las dependencias, crear el repo, CI, `AGENTS.md` y los primeros ADRs.
*Listo cuando:* un "hola mundo" compila para los tres chips en CI.
**Hecho el 2026-12-27.** Ocupa entre 336 y 360 KB, y arrancó en un ESP32-WROOM-32. Falta probarlo en C3 y S3.

**Fase 1 — Viabilidad en el C3 y núcleo.** Primero, tres mediciones de flash y RAM, casi sin lógica:

1. WiFi + web + BLE.
2. Lo anterior + **Matter**, agregado de verdad a Google Home y prendiendo un LED por voz.
3. WiFi + web + MQTT con TLS.

Resultados: [MEDICIONES.md](MEDICIONES.md). Hechas la primera y la tercera, en un ESP32 y
un C3. La segunda, en un C3 y casi completa.
Matter queda en el C3 ([ADR 0007](adr/0007-matter-on-the-c3.md)). El 2026-12-28 se agregó a Google Home y
prende un LED desde la app; falta probarlo por voz.

Se repite la segunda en la Heltec. **Punto de decisión:** Matter en el C3 se confirma si entra en la
partición de 1,875 MB con al menos 15 % libre, y si quedan 40 KB de RAM libres en el peor momento.
Son metas propuestas, a ajustar con los primeros números. Si no se cumplen, se pasa al puente de §7.

Después, identidad con sus claves, esquema de configuración, hora y zona horaria, logs, WiFi y AP de
rescate.
*Listo cuando:* hay mediciones reales, la decisión está en un ADR y el núcleo corre en el C3 y en la Mac.

**Fase 2 — Web, API, tokens y backup.** Login, tokens, OpenAPI, OTA con rollback y simulador.
*Listo cuando:* una placa se configura y se actualiza sin cable, otra IA la maneja con sólo
`openapi.json` y un token, y un backup restaurado en otra placa la reemplaza.

**Fase 3 — Google Home y BLE.** Matter sobre las entidades, configuración inicial y emparejamiento.
*Listo cuando:* un equipo nuevo se agrega desde la app Google Home, se maneja por voz con el Home Mini
y sigue funcionando después de reiniciarlo y de actualizarlo.
**Acá la base ya sirve para proyectos: versión 0.1 y plantilla.**

**Fase 4 — Pantalla y módulos locales.** OLED de la Heltec, sensor de detección, notificación externa,
telemetría y serie.
*Listo cuando:* un sensor de puerta suena, se ve en la pantalla y aparece en Google Home.

**Fase 5 — Malla.** ESP-NOW, LoRa, canales, mensajes directos, administración remota, beacon, vecinos,
guardar y reenviar, y modo gateway con puente Matter.
*Listo cuando:* un sensor sin WiFi aparece en Google Home a través de otra placa, y un mensaje
repetido o alterado se rechaza.

**Fase 6 — GPS, datos móviles, MQTT y energía.** Posición con envío inteligente, cambio entre WiFi y 4G,
sueño, y MQTT como salida de datos, con discovery de Home Assistant opcional.
*Listo cuando:* un equipo a batería y sin WiFi reporta su posición por MQTT, con consumo medido.

**Fase 7 — Cámara.** Todas las opciones, encuadre, video en vivo, SD y timelapse, en ESP32-CAM y S3.
Después, PrusaCam reconstruida sobre la base, con el crate `prusa`.
*Listo cuando:* iguala a la 1.1.0, el zoom está probado también en el OV2640, y transmite 48 h sin
reinicios. Hasta entonces, la cámara de la impresora sigue con su firmware actual.

**Fase 8 — MCP para IA.** Experimental. Hasta entonces, la IA usa la API con `openapi.json`.

## 11. Ideas para sumar después

- **Módulo CC1101**, para controles remotos simples. Es un buen primer proyecto real sobre la 0.1.
  Abrir un portón por voz necesita una traba propia, para que no lo abra cualquiera que hable cerca del parlante.
- **Reglas locales** ("si pasa X, hacé Y") que funcionan sin Google ni internet.
- **Instalador web**: grabar una placa desde el navegador, sin herramientas.
- **Vista de flota**: un equipo muestra a los demás, con nombre, versión y señal.

## 12. Decisiones

**Tomadas el 2026-12-27:** repo público, nombre `esp32-base`, licencia MIT o Apache-2.0, Matter primero.

**Pendientes:**

1. **¿Se acepta grabar un eFuse** en C3 y S3 para cifrar la clave de WiFi? Propuesta: opcional y apagado
   por defecto.
2. **¿Tiene que hablar con nodos Meshtastic?** Propuesta: no, un protocolo propio con sus mismas ideas.
   Ser compatible obliga a seguir sus cambios y a heredar sus límites. Si hace falta, un módulo puente
   puede conectarse por serie o MQTT a un nodo Meshtastic real.

## Fuentes

- [esp-rs/esp-idf](https://github.com/esp-rs/esp-idf) · [esp-idf-template](https://github.com/esp-rs/esp-idf-template) · [esp-hal](https://github.com/esp-rs/esp-hal)
- [rs-matter](https://github.com/project-chip/rs-matter) · [rs-matter-espidf](https://github.com/sysgrok/rs-matter-espidf)
- [lora-rs](https://github.com/lora-rs/lora-rs) · [esp32-camera](https://github.com/espressif/esp32-camera) · [Meshtastic](https://github.com/meshtastic/firmware)
- [Home Assistant: MQTT](https://www.home-assistant.io/integrations/mqtt/) · [Home Assistant: Google Assistant](https://www.home-assistant.io/integrations/google_assistant/)
- Google Home: [controladores Matter](https://support.google.com/googlehome/answer/12391458?hl=en) · [tipos soportados](https://developers.home.google.com/matter/supported-devices) · [equipos de prueba](https://developers.home.google.com/matter/integration/pair)
- [Google Home: probar una integración Matter](https://developers.home.google.com/matter/test) · [ESP-IDF: cifrado de NVS](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c3/api-reference/storage/nvs_encryption.html)
