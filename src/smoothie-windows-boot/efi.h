#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef uint64_t EfiStatus;
typedef void *EfiHandle;
typedef uint16_t Char16;

typedef struct {
    uint32_t a;
    uint16_t b, c;
    uint8_t d[8];
} EfiGuid;

#define EFI_ERROR(status) (((status) >> 63) != 0)
#define EFI_SUCCESS 0ULL
#define EFI_BUFFER_TOO_SMALL (1ULL << 63 | 5)
#define EFI_NOT_FOUND (1ULL << 63 | 14)

#define EFI_VARIABLE_KEPT_AND_SHARED 7U
#define EFI_LOADER_DATA 2
#define EFI_BY_PROTOCOL 2
#define EFI_FILE_READ 1ULL
#define EFI_RESET_COLD 0

typedef struct {
    uint8_t type, subtype, length[2];
} DevicePath;

typedef struct {
    uint16_t scan_code;
    Char16 unicode;
} InputKey;

typedef struct SimpleInput SimpleInput;
struct SimpleInput {
    EfiStatus (*reset)(SimpleInput *self, uint8_t extended);
    EfiStatus (*read_key)(SimpleInput *self, InputKey *key);
    void *wait_for_key;
};

typedef struct SimpleOutput SimpleOutput;
struct SimpleOutput {
    void *reset;
    EfiStatus (*write)(SimpleOutput *self, const Char16 *text);
};

typedef struct EfiFile EfiFile;
struct EfiFile {
    uint64_t revision;
    EfiStatus (*open)(EfiFile *self, EfiFile **opened, const Char16 *name, uint64_t mode,
                      uint64_t attributes);
    EfiStatus (*close)(EfiFile *self);
};

typedef struct FileSystem FileSystem;
struct FileSystem {
    uint64_t revision;
    EfiStatus (*open_volume)(FileSystem *self, EfiFile **root);
};

typedef struct {
    uint8_t header[24];
    void *time[4];
    void *virtual_memory[2];
    EfiStatus (*get_variable)(const Char16 *name, const EfiGuid *vendor, uint32_t *attributes,
                              size_t *size, void *data);
    void *next_variable;
    EfiStatus (*set_variable)(const Char16 *name, const EfiGuid *vendor, uint32_t attributes,
                              size_t size, const void *data);
    void *next_count;
    void (*reset_system)(int type, EfiStatus status, size_t size, const Char16 *data);
} RuntimeServices;

typedef struct {
    uint8_t header[24];
    void *task_priority[2];
    void *pages_and_map[3];
    EfiStatus (*allocate_pool)(int type, size_t size, void **buffer);
    EfiStatus (*free_pool)(void *buffer);
    void *events[6];
    void *install_protocol[3];
    EfiStatus (*handle_protocol)(EfiHandle handle, const EfiGuid *protocol, void **interface);
    void *reserved;
    void *register_notify;
    void *locate_handle;
    void *locate_device_path;
    void *install_configuration;
    EfiStatus (*load_image)(uint8_t boot_policy, EfiHandle parent, const DevicePath *path,
                            void *source, size_t source_size, EfiHandle *image);
    EfiStatus (*start_image)(EfiHandle image, size_t *exit_size, Char16 **exit_data);
    void *exit;
    EfiStatus (*unload_image)(EfiHandle image);
    void *exit_boot_services;
    void *next_count;
    EfiStatus (*stall)(size_t microseconds);
    void *watchdog;
    void *controllers[2];
    void *protocols[3];
    void *per_handle;
    EfiStatus (*locate_handle_buffer)(int by, const EfiGuid *protocol, void *key, size_t *count,
                                      EfiHandle **handles);
} BootServices;

typedef struct {
    uint8_t header[24];
    Char16 *vendor;
    uint32_t revision;
    EfiHandle input_handle;
    SimpleInput *input;
    EfiHandle output_handle;
    SimpleOutput *output;
    EfiHandle error_handle;
    SimpleOutput *error;
    RuntimeServices *runtime;
    BootServices *boot;
} SystemTable;
