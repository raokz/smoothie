# El instalador y los discos

## Qué y por qué

Hoy el instalador ofrece tres caminos: borrar un disco entero, usar un espacio libre o achicar otro
sistema. Alcanza para el caso simple, pero quien tiene Windows con BitLocker, dos discos, una partición
`/home` que quiere conservar o ganas de decidir los tamaños no tiene por dónde. Esto agrega:

1. dual boot con Windows en más casos;
2. reinstalar sin perder `/home`;
3. elegir el tamaño del sistema y la swap;
4. usar un segundo disco;
5. elegir a mano qué particiones se borran y dónde va Smoothie.

Lo que no cambia: nada se escribe antes de Confirmar, lo que no se puede leer se rechaza, el motor
decide y las pantallas solo muestran, y Revisar nombra todo lo que se pierde.

## Decisiones

**Dual boot.** Un volumen BitLocker deja de bloquear el disco entero: solo no se puede achicar (se hace
desde Windows), y el espacio libre de ese disco se ofrece. Si Windows está en otro disco, el menú de
arranque gana una entrada: un programa EFI chico (`src/smoothie-windows-boot`) le pide al firmware que el
próximo arranque sea Windows y reinicia. Windows arranca así como si Smoothie no estuviera, y BitLocker no
pide la clave de recuperación. Para Windows en el mismo ESP, systemd-boot hace lo mismo
(`reboot-for-bitlocker`).

**`/home`.** Dos caminos según lo que haya. Si el disco tiene Smoothie, la página de discos ofrece
reinstalar conservando los archivos: es la reparación que ya existía, puesta donde la gente la busca. Si
hay una partición `/home` suelta (ext4, XFS o Btrfs, sin cifrar), se puede usar como está: no se formatea
y la cuenta toma el dueño de la carpeta con su nombre.

**Tamaños.** El sistema puede ocupar menos que todo el lugar (mínimo 30 GiB; lo demás queda libre). La
swap puede ser automática (como hasta ahora), ninguna o de un tamaño elegido.

**Segundo disco.** Se borra entero y pasa a ser `/home`, en Btrfs. Si la instalación va cifrada, también
él: lo abre un archivo de clave guardado en el sistema cifrado, y además la contraseña del disco, para
poder recuperarlo solo. Se escribe recién cuando el sistema ya está copiado, así una falla anterior no lo
toca.

**A mano.** Se marcan las particiones a borrar y se elige en cuál de los espacios resultantes va Smoothie.
El motor arma ahí su partición de arranque y la del sistema con las mismas reglas de siempre; no se puede
llegar a una disposición que el arranque, el deshacer o las comprobaciones no conozcan. Pide escribir
ERASE cuando se borra algo.

## Caminos considerados

- **Un editor de particiones libre** (tipo GParted, con puntos de montaje y formatos a gusto): el que más
  permite, pero el deshacer, el arranque firmado y las comprobaciones dependen de la disposición; cada
  combinación sería un modo de fallar en el disco de alguien.
- **Mandar a un particionador externo** (cfdisk) y volver a leer: poco código, pero pierde lo mejor del
  instalador: nada se escribe hasta confirmar.
- **Elegido: "a mano" = qué se borra y dónde va**, con el motor armando el resto. Cubre los casos
  pedidos sin abrir disposiciones no probadas.

Fuera de esto: RAID, LVM, un sistema repartido en dos discos, `/home` cifrada de otro Linux.

## Protocolo

- `plan.kind` suma `manual{delete: [n], at_bytes}`.
- `plan.options{root_bytes?, swap, home}`: `swap` es `auto`, `none` o `size{bytes}`; `home` es `inside`,
  `disk{disk, sequence}` o `keep{disk, sequence, partition}`. Sin `options`, todo como antes.
- El plan responde con `swap`, `home`, `windows_elsewhere` y, en `beside`, `deleted`.
