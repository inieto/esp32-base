# Glosario

Siglas y palabras de dominio que usan [PLAN.md](PLAN.md) y [CONFIGURACION.md](CONFIGURACION.md),
agrupadas por tema. Si un documento nuevo suma un término, se agrega acá.

[Rust](#rust-y-compilación) · [Arquitectura](#arquitectura) · [Chips y placas](#chips-placas-y-memoria) ·
[Conexiones eléctricas](#conexiones-eléctricas-y-buses) · [Redes](#redes-y-protocolos) ·
[Domótica](#domótica) · [Radio y malla](#radio-lora-y-malla) · [Seguridad](#seguridad) ·
[Cámara](#cámara) · [Pantalla y sensores](#pantalla-y-sensores) · [Operación](#operación-y-diagnóstico) ·
[Proyecto](#proyecto-y-licencias)

## Rust y compilación

| Término | Qué es |
|---|---|
| **`alloc`** | Parte de Rust que permite memoria dinámica (listas, textos) sin sistema operativo |
| **Cargo** | La herramienta de Rust para compilar, probar y manejar dependencias |
| **`cargo-generate`** | Crea un proyecto nuevo a partir de una plantilla |
| **Crate** | Paquete de Rust: la unidad que se compila, se versiona y se reutiliza. Equivale a una librería. Cada módulo nuestro es un crate |
| **Driver** | Código que maneja un componente físico, como un sensor o una radio |
| **`esp-hal`** | Librería oficial de Espressif para usar sus chips desde Rust sin ESP-IDF. No es nuestra base, pero queda como alternativa |
| **ESP-IDF** | Sistema oficial de Espressif para programar el ESP32, en C. Incluye WiFi, BLE, web y más. Es nuestra base |
| **`esp-idf-svc`** | Crate que permite usar ESP-IDF desde Rust. La mantiene la comunidad |
| **`esp-radio`** | Crate de WiFi, BLE y ESP-NOW para `esp-hal` |
| **Feature** | Opción de Cargo que incluye o excluye código al compilar. Así se elige qué módulos lleva un proyecto |
| **Hilo y pila** | Un hilo es una tarea que corre en paralelo con otras. Cada uno reserva su pila, una porción de RAM |
| **`no_std`** | Código Rust que no necesita sistema operativo. Nuestro núcleo es así, y por eso corre en el ESP32 y en la Mac |
| **`std`** | La biblioteca estándar completa de Rust. Con ESP-IDF está disponible en el ESP32 |
| **Trait** | En Rust, lista de funciones que un tipo promete cumplir. Es la "interfaz" de otros lenguajes. Los puertos son traits |

## Arquitectura

| Término | Qué es |
|---|---|
| **Adaptador** | Código que cumple un puerto con una tecnología concreta: "guardar configuración" en la flash, o en un archivo de la Mac |
| **ADR** | *Architecture Decision Record*. Nota corta que registra una decisión de diseño y su porqué |
| **Arquitectura hexagonal** | Separa la lógica de la tecnología. El núcleo define puertos y los adaptadores los cumplen, así la lógica se prueba sin hardware |
| **Casos de uso** | Las acciones del sistema: configurar, autenticar, actualizar |
| **Dominio** | Los conceptos y reglas propios del problema, sin detalles técnicos |
| **Entidad** | Algo que el equipo muestra o permite controlar: una temperatura, una luz, un botón. Mismo sentido que en Home Assistant |
| **Manifiesto** | Declaración de lo que ofrece un módulo: entidades, comandos, opciones y pines. De ahí salen la web, la API y Home Assistant |
| **Módulo** | Función que se activa o no por proyecto: LoRa, GPS, cámara |
| **Núcleo (`core`)** | La lógica común, que no conoce ESP-IDF ni el hardware |
| **Puerto** | Interfaz que el núcleo define para hablar con el exterior: `Camera`, `Link`, `Display`. No es un puerto de red |
| **Simulador** | El mismo núcleo corriendo en la Mac, para probar la web y la API sin placa |
| **SOLID** | Cinco principios de diseño: responsabilidad única, abierto/cerrado, sustitución, segregación de interfaces e inversión de dependencias |
| **`testkit`** | Crate con adaptadores falsos y pruebas comunes para todos los puertos |

## Chips, placas y memoria

| Término | Qué es |
|---|---|
| **ESP32** | Familia de microcontroladores de Espressif con WiFi y Bluetooth. A secas, el modelo original, que usa la ESP32-CAM |
| **ESP32-C3** | Modelo económico, de un núcleo. Es nuestro piso. No soporta cámara |
| **ESP32-S3** | Modelo superior, de dos núcleos y más pines. Soporta cámara |
| **ESP32-CAM** | Placa de AI Thinker con ESP32, cámara y ranura SD |
| **Heltec V3** | Placa con ESP32-S3, radio LoRa SX1262 y pantalla OLED |
| **T114** | Placa Heltec con Meshtastic. No usa un ESP32, así que queda fuera de esta base |
| **DMA** | *Direct Memory Access*. Mueve datos a memoria sin ocupar al procesador |
| **eFuse** | Memoria del chip que se graba una sola vez. **Es irreversible** |
| **Flash** | Memoria permanente, donde están el programa y la configuración. 4 MB en las placas chicas |
| **NVS** | *Non-Volatile Storage*. Zona de la flash para guardar opciones como pares clave y valor |
| **Partición** | Cada división de la flash: programa, configuración, volcado de fallas |
| **PSRAM** | RAM adicional, más lenta y fuera del procesador. La cámara la necesita. El C3 no tiene |
| **RAM** | Memoria de trabajo. Se borra al apagar. Es el recurso más escaso del C3 |
| **RTC** | *Real-Time Clock*. Parte del chip que sigue activa durante el sueño. Su memoria sobrevive a un reinicio, pero no a un corte de energía |
| **KB / MB** | Kilobyte y megabyte: unidades de memoria |

## Conexiones eléctricas y buses

| Término | Qué es |
|---|---|
| **DIO2** | Pin del SX1262 que en la Heltec conmuta la antena entre enviar y recibir |
| **GPIO** | Pin de uso general, de entrada o salida. GPIO36 es el pin número 36 |
| **I2C** | Bus de dos cables para pantallas y sensores. **SDA** lleva los datos y **SCL** el reloj |
| **I2S** | Bus pensado para audio. El ESP32 original lo usa también para recibir la imagen de la cámara |
| **LCD_CAM** | Periférico del S3 para pantallas y cámaras |
| **Modbus** | Protocolo industrial, usado por medidores e inversores |
| **Pull-up** | Resistencia que mantiene un pin en estado alto cuando no hay nada conectado |
| **PWM** | Prender y apagar muy rápido para regular intensidad, como la de una luz |
| **SPI** | Bus rápido de cuatro cables, para radios LoRa y tarjetas SD |
| **UART** | Puerto serie. Lo usan el GPS, el módem y la consola |
| **USB** | Conexión con la computadora, para grabar el programa y ver la consola |
| **Vext** | Salida de alimentación de la Heltec que el programa prende y apaga. Alimenta la pantalla |

## Redes y protocolos

| Término | Qué es |
|---|---|
| **AP** | *Access Point*. El equipo crea su propia red WiFi. El **AP de rescate** aparece cuando no logra conectarse a la tuya |
| **API** | Interfaz para que otros programas usen el equipo |
| **REST** | Estilo de API sobre HTTP. **GET** consulta, **POST** crea o ejecuta, **PUT** modifica y **DELETE** borra |
| **BLE** | *Bluetooth Low Energy*. Bluetooth de bajo consumo. Se usa para la configuración inicial desde el celular |
| **DHCP** | El router asigna la dirección automáticamente. Lo contrario de una IP fija |
| **Gateway** | Equipo que une dos redes, por ejemplo la malla LoRa con el WiFi. En la configuración de IP fija, es el router |
| **GPRS / 2G** | Red celular vieja de datos. Se evita en diseños nuevos |
| **LTE Cat-1** | Variante de 4G para dispositivos, de velocidad moderada. La usan los módems **A76xx** |
| **SIM800L** | Módem barato que sólo funciona en 2G |
| **HTTP / HTTPS** | Protocolo de la web. HTTPS es la versión cifrada |
| **IP** | Dirección de un equipo en la red. **IPv6** es la versión nueva, que Matter necesita |
| **JSON** | Formato de texto para intercambiar datos |
| **MAC** | Número de fábrica que identifica la radio de cada equipo |
| **mDNS** | Permite entrar por nombre, como `http://porton.local`, sin saber la IP |
| **NTP** | Protocolo para obtener la hora de internet |
| **OpenAPI** | Formato estándar que describe una API. Con ese archivo, otra IA sabe cómo usar el equipo |
| **PPP** | Protocolo para tener internet a través de un módem por puerto serie |
| **Provisioning** | Configuración inicial de un equipo nuevo, sobre todo su WiFi |
| **Syslog** | Protocolo para enviar logs a un servidor |
| **UDP** | Envío de datos por red sin confirmación de llegada |
| **URL** | Dirección web |

## Domótica

| Término | Qué es |
|---|---|
| **Broker** | Servidor central de MQTT, que recibe y reparte los mensajes |
| **Discovery** | Mensaje con el que el equipo se presenta solo en Home Assistant, sin configurar nada a mano |
| **ESPHome** | Proyecto para crear dispositivos de Home Assistant con un archivo de configuración. Referencia de diseño |
| **Certificación** | Aprobación oficial para vender un producto Matter. Un equipo casero funciona sin ella, con un ID de prueba |
| **Controlador Matter** | Equipo que maneja a los demás. En casa, el Google Home Mini |
| **HA (Home Assistant)** | Sistema libre de domótica que corre en una computadora de tu casa. Opcional en este proyecto |
| **IA** | Inteligencia artificial. Acá, un asistente que usa el equipo por la API o por MCP |
| **Matter** | Estándar de domótica compartido por Google, Apple, Amazon y otros. Un equipo Matter se conecta directo a Google Home, sin Home Assistant. Es nuestro camino principal |
| **MCP** | *Model Context Protocol*. Estándar para que una IA use herramientas externas. Expone los comandos del equipo a un asistente |
| **MQTT** | Protocolo liviano de mensajes. Los equipos publican en "temas" y otros se suscriben |
| **Nabu Casa** | Servicio pago que conecta Home Assistant con Google Home y Alexa. No lo necesitamos |
| **Puente Matter** | Equipo o programa que muestra en Matter dispositivos que no lo hablan, como un sensor por ESP-NOW |
| **`rs-matter`** | Implementación de Matter en Rust |
| **Works with Google Home** | Sello de certificación de Google para productos comerciales |

## Radio, LoRa y malla

| Término | Qué es |
|---|---|
| **AU915** | Plan de frecuencias de LoRaWAN de 915 a 928 MHz. En Argentina la banda libre es 902–928 MHz |
| **Ancho de banda, *spreading factor*, *coding rate*** | Los tres ajustes de LoRa. Definen el equilibrio entre alcance y velocidad. Un **preset** los agrupa con un nombre |
| **Beacon** | Mensaje periódico que invita a otros equipos a sumarse a la malla |
| **Canal** | Grupo de conversación dentro de la malla, abierto o privado. En WiFi, en cambio, es la frecuencia |
| **CC1101** | Radio para controles remotos simples, como el del portón |
| **ESP-NOW** | Protocolo de Espressif para que dos ESP32 se hablen directo, sin router |
| **Hop (salto)** | Cada reenvío de un mensaje por un nodo intermedio |
| **LoRa** | Radio de largo alcance, bajo consumo y muy poca velocidad |
| **LoRaWAN** | Red con servidores construida sobre LoRa. No la usamos |
| **Malla (*mesh*)** | Red donde los equipos se reenvían mensajes entre sí |
| **Meshtastic** | Proyecto libre de mensajería en malla sobre LoRa. Referencia para identidad, canales y configuración |
| **MHz** | Megahertz, unidad de frecuencia |
| **Nodo** | Cada equipo de la malla |
| **RF** | Radiofrecuencia |
| **RSSI / SNR** | Potencia de la señal recibida, y cuánto se distingue del ruido |
| **dBm** | Unidad de potencia de radio. Entre −50 y −65 es buena señal; −85 es débil |
| **SX1262** | Chip de radio LoRa de la Heltec V3 |
| **TCXO** | Reloj de precisión que mantiene estable la frecuencia de la radio |
| **Tiempo de aire** | Cuánto ocupa la radio cada mensaje. En LoRa es muy limitado |
| **TAK** | Sistema de mapas tácticos que Meshtastic soporta. Queda afuera |

## Seguridad

| Término | Qué es |
|---|---|
| **AEAD** | Cifrado que además detecta si alguien alteró el mensaje |
| **AES** | Algoritmo de cifrado estándar. El ESP32 lo acelera por hardware |
| **Ataque de repetición** | Grabar un mensaje válido y reenviarlo después, por ejemplo "abrir portón". Se evita con un contador |
| **Clave pública y privada** | Par de claves. La pública se comparte; la privada nunca sale del equipo. Permiten cifrar para alguien y firmar |
| **Código de recuperación** | Código que genera el equipo para abrir un backup cifrado. Se muestra una sola vez |
| **Ed25519** | Algoritmo para firmar mensajes |
| **Flash Encryption** | Cifra toda la flash. Es irreversible y queda fuera de alcance |
| **Hash / SHA-256** | Huella de un dato que no se puede revertir. De los tokens se guarda sólo el hash |
| **HMAC** | Código calculado con una clave secreta. El C3 y el S3 tienen hardware para esto, y se usa para cifrar la NVS |
| **PBKDF2** | Método lento a propósito para guardar contraseñas y dificultar que se adivinen |
| **PIN** | Número corto para emparejar por Bluetooth o bloquear la pantalla |
| **PSK** | *Pre-Shared Key*. Clave compartida entre todos los miembros de un canal o de una red WiFi |
| **RSA** | Algoritmo de clave pública usado en conexiones web seguras |
| **Secure Boot** | El chip acepta sólo programas firmados. Es irreversible y queda fuera de alcance |
| **TLS** | Cifrado de las conexiones de red. Es la "S" de HTTPS |
| **Token** | Clave larga que se le da a un programa para usar la API, con permisos y revocable |
| **X25519** | Algoritmo para que dos equipos acuerden una clave secreta. Se usa en los mensajes directos |

## Cámara

| Término | Qué es |
|---|---|
| **Balance de blancos** | Ajuste para que el blanco se vea blanco según la luz |
| **Encuadre (*framing*)** | Qué parte de la escena entra en la imagen: zoom y posición |
| **EXIF** | Datos que viajan dentro de una foto: fecha, sensor, rotación |
| **Exposición** | Cuánta luz recibe el sensor en cada imagen |
| **Ganancia** | Amplificación de la señal. Más ganancia da más brillo y más ruido |
| **`FramePool`** | Grupo fijo de espacios de memoria para imágenes, que varios módulos leen sin copiarlas |
| **Gamma** | Corrección de tonos para que las zonas oscuras se vean naturales |
| **JPEG** | Formato de imagen comprimida |
| **MJPEG** | Video hecho de imágenes JPEG seguidas |
| **OV2640, OV3660, OV5640** | Sensores de OmniVision que generan JPEG por sí mismos. Son los soportados |
| **OV7670, GC0308** | Sensores sin JPEG propio. No se soportan |
| **Paneo (*pan*)** | Mover la zona visible hacia un lado, arriba o abajo |
| **Timelapse** | Fotos cada cierto tiempo, para ver un proceso acelerado |
| ***Windowing*** | El sensor lee sólo una zona de su superficie. Así se hace el zoom sin gastar procesador |

## Pantalla y sensores

| Término | Qué es |
|---|---|
| **Buzzer** | Zumbador para avisos sonoros |
| **Encoder** | Perilla giratoria que informa cuánto y hacia dónde se gira |
| **OLED** | Pantalla donde cada punto emite su propia luz. Se puede marcar si muestra siempre lo mismo |
| **TFT** | Pantalla a color con luz de fondo |
| **SSD1306, SH1106, SH1107** | Chips que controlan pantallas OLED chicas |
| **BME280, SHT** | Sensores de ambiente. El BME280 mide temperatura, humedad y presión; los SHT, temperatura y humedad |
| **CO₂** | Dióxido de carbono, indicador de aire viciado |
| **INA219, INA260** | Sensores de tensión y corriente, para medir consumo |
| **GNSS / GPS** | Posición por satélite. GNSS es el nombre general y GPS el sistema de Estados Unidos |
| **NMEA** | Formato de texto en que los GPS informan la posición |
| **Telemetría** | Mediciones que el equipo envía periódicamente |

## Operación y diagnóstico

| Término | Qué es |
|---|---|
| **Backup** | Copia de la configuración y las claves para restaurar o reemplazar un equipo |
| **CI** | *Continuous Integration*. Compila y prueba cada cambio automáticamente en GitHub |
| **Coredump** | Volcado del estado del equipo en el momento de una falla, para analizarla después |
| **Firmware** | El programa que corre en el equipo |
| **Heartbeat (latido)** | Señal periódica de que el equipo sigue funcionando |
| **LED** | Luz indicadora de la placa |
| **OTA** | *Over The Air*. Actualizar el firmware por la red, sin cable |
| **POSIX (zona horaria)** | Formato de texto para indicar la zona horaria. `<-03>3` es Argentina |
| **QR** | Código que se escanea con el celular |
| **Rollback** | Volver solo a la versión anterior si la nueva falla |
| **SD** | Tarjeta de memoria |
| **Sueño liviano y profundo** | Modos de ahorro. En el profundo se apaga casi todo y al despertar el equipo arranca de nuevo |

## Proyecto y licencias

| Término | Qué es |
|---|---|
| **`AGENTS.md`, `CLAUDE.md`** | Archivos con las reglas del repo para asistentes de IA |
| **Commit** | Cambio guardado en el historial de git. Fijar un commit es usar esa versión exacta |
| **Fork** | Copia de un proyecto que sigue su propio camino |
| **GPL-3.0** | Licencia libre que obliga a publicar bajo la misma licencia los programas derivados que se distribuyan. Es la de Meshtastic |
| **MIT, Apache-2.0** | Licencias libres permisivas. Son las propuestas para esta base |
| **PrusaConnect** | Servicio en la nube de Prusa. Recibe las fotos de la cámara |
| **PrusaLink** | Conexión local con la impresora, que informa su estado |
| **`repo-security-report`** | Tu herramienta para revisar la seguridad de un repo y sus dependencias |
| **D1 a D6** | Las decisiones numeradas de [PLAN.md](PLAN.md#1-decisiones-principales) |
