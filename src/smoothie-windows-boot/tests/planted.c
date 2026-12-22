// windows.efi, after giving the firmware the entry a Windows install would have made.

#define efi_main windows_main
#include "../windows.c"
#undef efi_main

#define PLANTED 0x0077
#define ACTIVE 1
#define FIRST_SECTOR 2048
#define SECTORS 131072

static const uint8_t windows_partition[SIGNATURE_BYTES] = {0x01, 0x00, 0x57, 0x57, 0x57, 0x57, 0x57, 0x57,
                                                           0x57, 0x57, 0x57, 0x57, 0x57, 0x57, 0x57, 0x57};

static void put_number(uint8_t *at, uint64_t number, size_t bytes) {
    for (size_t byte = 0; byte < bytes; byte++) at[byte] = (uint8_t)(number >> (8 * byte));
}

EfiStatus efi_main(EfiHandle self, SystemTable *system) {
    static uint8_t entry[256];
    static const Char16 name[] = u"Windows Boot Manager";
    size_t file_bytes = sizeof(DevicePath) + sizeof(windows_loader);
    size_t at = 6 + sizeof(name);
    put_number(entry, ACTIVE, 4);
    put_number(entry + 4, HARD_DRIVE_BYTES + file_bytes + sizeof(DevicePath), 2);
    memcpy(entry + 6, name, sizeof(name));
    uint8_t *drive = entry + at;
    drive[0] = MEDIA;
    drive[1] = MEDIA_HARD_DRIVE;
    put_number(drive + 2, HARD_DRIVE_BYTES, 2);
    put_number(drive + 4, 1, 4);
    put_number(drive + 8, FIRST_SECTOR, 8);
    put_number(drive + 16, SECTORS, 8);
    memcpy(drive + SIGNATURE_AT, windows_partition, SIGNATURE_BYTES);
    drive[40] = 2;
    drive[41] = 2;
    uint8_t *file = drive + HARD_DRIVE_BYTES;
    file[0] = MEDIA;
    file[1] = MEDIA_FILE;
    put_number(file + 2, file_bytes, 2);
    memcpy(file + sizeof(DevicePath), windows_loader, sizeof(windows_loader));
    uint8_t *end = file + file_bytes;
    end[0] = PATH_END;
    end[1] = 0xff;
    put_number(end + 2, sizeof(DevicePath), 2);
    size_t bytes = (size_t)(end - entry) + sizeof(DevicePath);
    uint16_t order = PLANTED;
    RuntimeServices *runtime = system->runtime;
    runtime->set_variable(u"Boot0077", &global_variable, EFI_VARIABLE_KEPT_AND_SHARED, bytes, entry);
    runtime->set_variable(u"BootOrder", &global_variable, EFI_VARIABLE_KEPT_AND_SHARED, sizeof(order), &order);
    system->output->write(system->output, u"\r\nPLANTED\r\n");
    return windows_main(self, system);
}
