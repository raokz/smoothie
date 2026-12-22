// Starts the Windows of another disk from Smoothie's start menu.
//
// Handing over straight from here would leave this program in the measurements BitLocker checks, and
// Windows would ask for its recovery key. So the firmware is told to start Windows itself, once
// (BootNext), and the computer restarts. Only a Windows the firmware has no entry for is started
// from here.

#include "efi.h"

#define MOST_ENTRIES 256
#define MOST_ENTRY_BYTES 4096
#define MEDIA 4
#define MEDIA_HARD_DRIVE 1
#define MEDIA_FILE 4
#define PATH_END 0x7f
#define SIGNATURE_AT 24
#define SIGNATURE_BYTES 16
#define HARD_DRIVE_BYTES 42
#define SECONDS_SHOWN 15

static const EfiGuid global_variable = {
    0x8be4df61, 0x93ca, 0x11d2, {0xaa, 0x0d, 0x00, 0xe0, 0x98, 0x03, 0x2b, 0x8c}};
static const EfiGuid file_system_protocol = {
    0x964e5b22, 0x6459, 0x11d2, {0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b}};
static const EfiGuid device_path_protocol = {
    0x09576e91, 0x6d3f, 0x11d2, {0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b}};

static const Char16 windows_loader[] = u"\\EFI\\Microsoft\\Boot\\bootmgfw.efi";

typedef struct {
    EfiHandle *handles;
    size_t count;
} Volumes;

void *memcpy(void *to, const void *from, size_t bytes) {
    uint8_t *out = to;
    const uint8_t *in = from;
    for (size_t at = 0; at < bytes; at++) out[at] = in[at];
    return to;
}

void *memset(void *to, int value, size_t bytes) {
    uint8_t *out = to;
    for (size_t at = 0; at < bytes; at++) out[at] = (uint8_t)value;
    return to;
}

static bool same_bytes(const uint8_t *one, const uint8_t *other, size_t bytes) {
    for (size_t at = 0; at < bytes; at++)
        if (one[at] != other[at]) return false;
    return true;
}

static size_t node_bytes(const DevicePath *node) {
    return (size_t)node->length[0] | (size_t)node->length[1] << 8;
}

static Char16 lower(Char16 letter) {
    return letter >= u'A' && letter <= u'Z' ? (Char16)(letter + 32) : letter;
}

static bool names_windows(const uint8_t *text, size_t bytes) {
    size_t letters = sizeof(windows_loader) / sizeof(Char16);
    if (bytes < sizeof(windows_loader)) return false;
    for (size_t at = 0; at < letters; at++) {
        Char16 letter = (Char16)(text[2 * at] | text[2 * at + 1] << 8);
        if (lower(letter) != lower(windows_loader[at])) return false;
    }
    return true;
}

// The partition a Windows boot entry starts from, or NULL when the entry is not Windows'.
static const uint8_t *partition_of_windows(const uint8_t *entry, size_t bytes) {
    size_t at = 6;
    if (bytes < at) return NULL;
    size_t paths = (size_t)entry[4] | (size_t)entry[5] << 8;
    while (at + 2 <= bytes && (entry[at] || entry[at + 1])) at += 2;
    at += 2;
    if (at > bytes || paths > bytes - at) return NULL;
    size_t end = at + paths;
    const uint8_t *partition = NULL;
    while (end - at >= sizeof(DevicePath)) {
        const DevicePath *node = (const DevicePath *)(entry + at);
        size_t length = node_bytes(node);
        if (length < sizeof(DevicePath) || length > end - at || node->type == PATH_END) return NULL;
        if (node->type == MEDIA && node->subtype == MEDIA_HARD_DRIVE && length >= HARD_DRIVE_BYTES)
            partition = entry + at + SIGNATURE_AT;
        if (node->type == MEDIA && node->subtype == MEDIA_FILE)
            return names_windows(entry + at + sizeof(DevicePath), length - sizeof(DevicePath))
                       ? partition
                       : NULL;
        at += length;
    }
    return NULL;
}

static bool holds_windows(BootServices *boot, EfiHandle volume) {
    FileSystem *files = NULL;
    EfiFile *root = NULL, *loader = NULL;
    if (EFI_ERROR(boot->handle_protocol(volume, &file_system_protocol, (void **)&files)))
        return false;
    if (EFI_ERROR(files->open_volume(files, &root))) return false;
    bool found = !EFI_ERROR(root->open(root, &loader, windows_loader, EFI_FILE_READ, 0));
    if (found) loader->close(loader);
    root->close(root);
    return found;
}

static const DevicePath *path_of(BootServices *boot, EfiHandle volume, size_t *bytes) {
    const DevicePath *path = NULL;
    if (EFI_ERROR(boot->handle_protocol(volume, &device_path_protocol, (void **)&path))) return NULL;
    *bytes = 0;
    for (const DevicePath *node = path; node->type != PATH_END;) {
        *bytes += node_bytes(node);
        node = (const DevicePath *)((const uint8_t *)path + *bytes);
    }
    return path;
}

static bool is_on(BootServices *boot, EfiHandle volume, const uint8_t *partition) {
    size_t bytes = 0;
    const uint8_t *path = (const uint8_t *)path_of(boot, volume, &bytes);
    if (!path) return false;
    for (size_t at = 0; at < bytes;) {
        const DevicePath *node = (const DevicePath *)(path + at);
        size_t length = node_bytes(node);
        if (length < sizeof(DevicePath)) return false;
        if (node->type == MEDIA && node->subtype == MEDIA_HARD_DRIVE && length >= HARD_DRIVE_BYTES &&
            same_bytes(path + at + SIGNATURE_AT, partition, SIGNATURE_BYTES))
            return true;
        at += length;
    }
    return false;
}

static bool is_there(BootServices *boot, const Volumes *volumes, const uint8_t *partition) {
    for (size_t at = 0; at < volumes->count; at++)
        if (is_on(boot, volumes->handles[at], partition) && holds_windows(boot, volumes->handles[at]))
            return true;
    return false;
}

static void name_entry(Char16 *name, uint16_t number) {
    static const Char16 digits[] = u"0123456789ABCDEF";
    memcpy(name, u"Boot0000", 9 * sizeof(Char16));
    for (int at = 0; at < 4; at++) name[7 - at] = digits[number >> (4 * at) & 0xf];
}

static bool restart_into_windows(SystemTable *system, const Volumes *volumes) {
    static uint16_t order[MOST_ENTRIES];
    static uint8_t entry[MOST_ENTRY_BYTES];
    RuntimeServices *runtime = system->runtime;
    size_t bytes = sizeof(order);
    if (EFI_ERROR(runtime->get_variable(u"BootOrder", &global_variable, NULL, &bytes, order)))
        return false;
    for (size_t at = 0; at < bytes / sizeof(uint16_t); at++) {
        Char16 name[9];
        name_entry(name, order[at]);
        size_t entry_bytes = sizeof(entry);
        if (EFI_ERROR(runtime->get_variable(name, &global_variable, NULL, &entry_bytes, entry)))
            continue;
        const uint8_t *partition = partition_of_windows(entry, entry_bytes);
        if (!partition || !is_there(system->boot, volumes, partition)) continue;
        if (EFI_ERROR(runtime->set_variable(u"BootNext", &global_variable,
                                            EFI_VARIABLE_KEPT_AND_SHARED, sizeof(uint16_t),
                                            &order[at])))
            return false;
        runtime->reset_system(EFI_RESET_COLD, EFI_SUCCESS, 0, NULL);
        return true;
    }
    return false;
}

static EfiStatus start_from(BootServices *boot, EfiHandle self, EfiHandle volume) {
    size_t bytes = 0;
    const DevicePath *path = path_of(boot, volume, &bytes);
    if (!path) return EFI_NOT_FOUND;
    size_t file_bytes = sizeof(DevicePath) + sizeof(windows_loader);
    uint8_t *whole = NULL;
    EfiStatus status = boot->allocate_pool(EFI_LOADER_DATA, bytes + file_bytes + sizeof(DevicePath),
                                           (void **)&whole);
    if (EFI_ERROR(status)) return status;
    memcpy(whole, path, bytes);
    DevicePath file = {MEDIA, MEDIA_FILE, {(uint8_t)file_bytes, (uint8_t)(file_bytes >> 8)}};
    memcpy(whole + bytes, &file, sizeof(file));
    memcpy(whole + bytes + sizeof(file), windows_loader, sizeof(windows_loader));
    DevicePath end = {PATH_END, 0xff, {sizeof(DevicePath), 0}};
    memcpy(whole + bytes + file_bytes, &end, sizeof(end));
    EfiHandle image = NULL;
    status = boot->load_image(0, self, (const DevicePath *)whole, NULL, 0, &image);
    if (!EFI_ERROR(status)) status = boot->start_image(image, NULL, NULL);
    else if (image) boot->unload_image(image);
    boot->free_pool(whole);
    return status;
}

static void say_and_wait(SystemTable *system, const Char16 *text) {
    system->output->write(system->output, text);
    for (int tenths = 0; tenths < SECONDS_SHOWN * 10; tenths++) {
        InputKey key;
        if (system->input && !EFI_ERROR(system->input->read_key(system->input, &key))) return;
        system->boot->stall(100000);
    }
}

EfiStatus efi_main(EfiHandle self, SystemTable *system) {
    BootServices *boot = system->boot;
    Volumes volumes = {0};
    if (EFI_ERROR(boot->locate_handle_buffer(EFI_BY_PROTOCOL, &file_system_protocol, NULL,
                                             &volumes.count, &volumes.handles)))
        volumes.count = 0;
    if (restart_into_windows(system, &volumes)) return EFI_SUCCESS;
    for (size_t at = 0; at < volumes.count; at++)
        if (holds_windows(boot, volumes.handles[at])) {
            EfiStatus status = start_from(boot, self, volumes.handles[at]);
            say_and_wait(system, u"\r\nWindows did not start. Press a key to go back.\r\n");
            return status;
        }
    say_and_wait(system,
                 u"\r\nWindows was not found. Is its disk connected?\r\nPress a key to go back.\r\n");
    return EFI_NOT_FOUND;
}
