SMOOTHIE_MUX_VERSION = 1
SMOOTHIE_MUX_SITE = $(BR2_EXTERNAL_SMOOTHIE_WEB_PATH)/package/smoothie-mux/src
SMOOTHIE_MUX_SITE_METHOD = local
SMOOTHIE_MUX_LICENSE = MIT

define SMOOTHIE_MUX_BUILD_CMDS
	$(TARGET_CC) $(TARGET_CFLAGS) $(TARGET_LDFLAGS) -o $(@D)/smoothie-mux $(@D)/smoothie-mux.c
endef

define SMOOTHIE_MUX_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/smoothie-mux $(TARGET_DIR)/usr/sbin/smoothie-terminal
endef

$(eval $(generic-package))
