// Stands in for Windows' loader: says that it ran and turns the computer off.

#include "efi.h"

#define EFI_RESET_SHUTDOWN 2

EfiStatus efi_main(EfiHandle self, SystemTable *system) {
    static const EfiGuid global_variable = {
        0x8be4df61, 0x93ca, 0x11d2, {0xaa, 0x0d, 0x00, 0xe0, 0x98, 0x03, 0x2b, 0x8c}};
    uint16_t current = 0xffff;
    size_t bytes = sizeof(current);
    (void)self;
    system->runtime->get_variable(u"BootCurrent", &global_variable, NULL, &bytes, &current);
    system->output->write(system->output, current == 0x0077 ? u"\r\nFAKE-WINDOWS-BY-FIRMWARE\r\n"
                                                            : u"\r\nFAKE-WINDOWS-STARTED\r\n");
    system->runtime->reset_system(EFI_RESET_SHUTDOWN, EFI_SUCCESS, 0, NULL);
    return EFI_SUCCESS;
}
