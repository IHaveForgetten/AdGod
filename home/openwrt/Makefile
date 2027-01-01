include $(TOPDIR)/rules.mk

PKG_NAME:=adgod-home
PKG_VERSION:=1.0.2
PKG_RELEASE:=1

PKG_MAINTAINER:=AdGod
PKG_LICENSE:=GPL-3.0-or-later

PKG_BUILD_PARALLEL:=1
PKG_USE_MIPS16:=0

include $(INCLUDE_DIR)/package.mk

define Package/adgod-home
  SECTION:=net
  CATEGORY:=Network
  SUBMENU:=Web Servers/Proxies
  TITLE:=AdGod Home — Lightweight DNS ad blocker & privacy server
  URL:=https://github.com/IHaveForgetten/AdGod
  DEPENDS:=+ca-bundle
  CONFLICTS:=
endef

define Package/adgod-home/description
  AdGod Home is a lightweight, low-memory Rust DNS ad blocker and privacy server
  designed for routers (OpenWrt) and NAS devices. Supports UDP/TCP/DoH/DoT,
  AdGuard DNS syntax, DNS rewrites, split routing for PassWall/OpenClash
  coexistence, and an embedded Web management console.
endef

define Package/adgod-home/conffiles
/etc/config/adgod-home
/etc/adgod-home/AdGodHome.yaml
endef

# Supports x86_64, aarch64, arm (armv7), mipsel, riscv64 when building with Rust toolchain
define Build/Prepare
	mkdir -p $(PKG_BUILD_DIR)
	$(CP) ../Cargo.toml ../Cargo.lock ../build.rs ../src ../assets ../web $(PKG_BUILD_DIR)/
	rm -rf $(PKG_BUILD_DIR)/web/dist
endef

define Build/Compile
	( cd $(PKG_BUILD_DIR) && \
	  python3 web/build.py && \
	  cargo build --profile openwrt --locked --no-default-features \
	    --target $(subst aarch64,aarch64-unknown-linux-musl,$(subst x86_64,x86_64-unknown-linux-musl,$(subst arm,armv7-unknown-linux-musleabihf,$(subst riscv64,riscv64gc-unknown-linux-musl,$(ARCH))))) )
endef

define Package/adgod-home/install
	$(INSTALL_DIR) $(1)/usr/bin
	$(INSTALL_BIN) $(PKG_BUILD_DIR)/target/*/openwrt/adgod-home $(1)/usr/bin/adgod-home

	$(INSTALL_DIR) $(1)/etc/config
	$(INSTALL_CONF) ./files/adgod-home.config $(1)/etc/config/adgod-home

	$(INSTALL_DIR) $(1)/etc/init.d
	$(INSTALL_BIN) ./files/adgod-home.init $(1)/etc/init.d/adgod-home

	$(INSTALL_DIR) $(1)/etc/adgod-home
	$(INSTALL_DIR) $(1)/usr/share/adgod-home
	$(INSTALL_BIN) ./scripts/setup-dnsmasq.sh $(1)/usr/share/adgod-home/setup-dnsmasq.sh
endef

$(eval $(call Build/Package,adgod-home))
