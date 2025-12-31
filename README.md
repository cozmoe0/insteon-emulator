# Insteon-HomeKit Bridge

A Rust-based bridge that connects Insteon smart home devices to Apple HomeKit, enabling control through the Apple Home app on iPhone, iPad, Mac, and Apple Watch.

## Features

- **Full Insteon Device Support**: Control switches, dimmers, bulbs, and smart plugs
- **Native HomeKit Integration**: Seamless integration with Apple Home app
- **Real-time Communication**: Instant device status updates via Insteon PLM
- **Easy Configuration**: Simple TOML-based configuration
- **Lightweight & Fast**: Built with Rust for performance and reliability
- **Cross-Platform**: Works on Linux, macOS, and Windows

## Supported Devices

- **Switches**: On/Off control
- **Dimmers**: On/Off and brightness control
- **Smart Plugs**: On/Off control
- **Smart Outlets**: On/Off control

## Prerequisites

### Hardware

1. **Insteon PowerLinc Modem (PLM)**: Serial or USB PLM (2413S/2413U)
2. **Insteon Devices**: Any compatible Insteon switches, dimmers, plugs, or outlets
3. **Server**: A computer or Raspberry Pi to run the bridge
4. **Apple Device**: iPhone, iPad, or Mac with Home app

### Software

- **Rust**: Version 1.70 or later
- **Serial Port Access**: Permissions to access USB/serial devices

## Installation

### 1. Clone the Repository

```bash
git clone https://github.com/yourusername/insteon-homekit-bridge.git
cd insteon-homekit-bridge
```

### 2. Build the Project

```bash
cargo build --release
```

The compiled binary will be located at `target/release/insteon-homekit-bridge`.

### 3. Generate Configuration File

```bash
cargo run --release -- --generate-config
```

This creates a `config.toml` file with example configuration.

### 4. Configure Your Devices

Edit `config.toml` to match your setup:

```toml
[insteon]
serial_port = "/dev/ttyUSB0"  # Your PLM serial port
baud_rate = 19200

[homekit]
pin = "031-45-154"  # HomeKit pairing PIN
port = 8080

[[devices]]
address = "1A.2B.3C"        # Your device's Insteon address
name = "Living Room Light"   # Name shown in Apple Home
type = "dimmer"              # Device type
```

#### Finding Insteon Device Addresses

Your Insteon device address is usually:
- Printed on a label on the device
- Available in the Insteon app
- Format: `XX.XX.XX` (e.g., `1A.2B.3C`)

#### Device Types

- `switch` - On/Off switch
- `dimmer` - Dimmable light/bulb
- `plug` - Smart plug
- `outlet` - Smart outlet

### 5. Run the Bridge

```bash
cargo run --release
```

Or run the compiled binary directly:

```bash
./target/release/insteon-homekit-bridge
```

## Usage

### Pairing with Apple Home

1. Open the **Home** app on your iPhone or iPad
2. Tap the **+** button in the top right
3. Select **Add Accessory**
4. Tap **More Options...**
5. Select **Insteon-HomeKit Bridge**
6. Enter the PIN from your configuration (e.g., `031-45-154`)
7. Follow the on-screen instructions

### Controlling Devices

Once paired, your Insteon devices will appear in the Home app:

- **Switches/Plugs**: Tap to turn on/off
- **Dimmers**: Tap to turn on/off, long-press for brightness slider
- **Siri**: "Hey Siri, turn on the living room light"
- **Automation**: Create scenes and automations in the Home app

### Logging

Control log verbosity with the `RUST_LOG` environment variable:

```bash
# Info level (default)
RUST_LOG=info cargo run --release

# Debug level (more verbose)
RUST_LOG=debug cargo run --release

# Trace level (very verbose)
RUST_LOG=trace cargo run --release
```

## Running as a Service

### Linux (systemd)

1. Create a systemd service file at `/etc/systemd/system/insteon-homekit-bridge.service`:

```ini
[Unit]
Description=Insteon-HomeKit Bridge
After=network.target

[Service]
Type=simple
User=your-username
WorkingDirectory=/path/to/insteon-homekit-bridge
ExecStart=/path/to/insteon-homekit-bridge/target/release/insteon-homekit-bridge
Restart=always
RestartSec=10
Environment="RUST_LOG=info"

[Install]
WantedBy=multi-user.target
```

2. Enable and start the service:

```bash
sudo systemctl daemon-reload
sudo systemctl enable insteon-homekit-bridge
sudo systemctl start insteon-homekit-bridge
```

3. Check status:

```bash
sudo systemctl status insteon-homekit-bridge
```

## Troubleshooting

### Serial Port Access Denied

On Linux, add your user to the `dialout` group:

```bash
sudo usermod -a -G dialout $USER
```

Log out and back in for changes to take effect.

### Device Not Responding

1. Check that the device address is correct
2. Verify the device is linked to your PLM
3. Try requesting device status manually (run with `RUST_LOG=debug`)
4. Ensure the PLM is connected and powered

### HomeKit Pairing Failed

1. Verify the PIN matches your configuration
2. Check that port 8080 (or your configured port) is not in use
3. Ensure your iOS device is on the same network
4. Try restarting the bridge

### PLM Connection Issues

1. Verify the serial port path is correct:
   - Linux: `ls /dev/ttyUSB*` or `ls /dev/ttyACM*`
   - macOS: `ls /dev/tty.usbserial*`
   - Windows: Check Device Manager
2. Ensure baud rate is set to 19200
3. Check that no other application is using the PLM

## Architecture

```
┌─────────────────┐
│  Apple Home App │
└────────┬────────┘
         │ HomeKit Protocol
         │
┌────────▼────────────────┐
│  HomeKit Server (HAP)   │
│  ┌──────────────────┐   │
│  │  Bridge Manager  │   │
│  └────────┬─────────┘   │
└───────────┼─────────────┘
            │
┌───────────▼─────────────┐
│  Insteon Manager        │
│  ┌──────────────────┐   │
│  │  PLM Protocol    │   │
│  └────────┬─────────┘   │
└───────────┼─────────────┘
            │ Serial
┌───────────▼─────────────┐
│  Insteon PLM (2413U)    │
└───────────┬─────────────┘
            │ Insteon RF/Powerline
            │
┌───────────▼─────────────┐
│  Insteon Devices        │
│  • Switches             │
│  • Dimmers              │
│  • Plugs                │
│  • Outlets              │
└─────────────────────────┘
```

## Project Structure

```
insteon-homekit-bridge/
├── src/
│   ├── insteon/
│   │   ├── protocol.rs    # Insteon PLM protocol implementation
│   │   ├── device.rs      # Device models
│   │   ├── manager.rs     # Device manager
│   │   └── mod.rs
│   ├── homekit/
│   │   └── mod.rs         # HomeKit HAP integration
│   ├── bridge/
│   │   └── mod.rs         # Bridge coordinator
│   ├── config/
│   │   └── mod.rs         # Configuration management
│   ├── lib.rs             # Library root
│   └── main.rs            # Application entry point
├── Cargo.toml
├── config.example.toml    # Example configuration
└── README.md
```

## Development

### Running Tests

```bash
cargo test
```

### Building for Release

```bash
cargo build --release
```

### Code Style

This project uses standard Rust formatting:

```bash
cargo fmt
```

### Linting

```bash
cargo clippy
```

## Security Considerations

- Keep your `config.toml` file secure (it contains your HomeKit PIN)
- Use a strong, unique HomeKit PIN
- The bridge runs on your local network only
- HomeKit uses end-to-end encryption

## Contributing

Contributions are welcome! Please:

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests if applicable
5. Submit a pull request

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE) for details.

## Acknowledgments

- Built with the [HAP (HomeKit Accessory Protocol)](https://crates.io/crates/hap) Rust library
- Insteon protocol documentation from the community
- Inspired by other HomeKit bridge projects

## Support

For issues, questions, or contributions:
- Open an issue on GitHub
- Check existing issues for solutions
- Join the discussion in the Issues section

## Roadmap

Future enhancements:

- [ ] Web-based configuration UI
- [ ] Automatic device discovery
- [ ] Support for Insteon scenes
- [ ] Motion sensor support
- [ ] Thermostat support
- [ ] Energy monitoring
- [ ] Docker container
- [ ] Home Assistant integration

## FAQ

### Can I run this on a Raspberry Pi?

Yes! The bridge works great on Raspberry Pi. Make sure to:
1. Install Rust: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
2. Connect your Insteon PLM via USB
3. Follow the installation instructions above

### Does this replace the Insteon Hub?

Yes, this bridge can replace the Insteon Hub for HomeKit integration. You only need an Insteon PLM (2413U or 2413S).

### Will my devices still work with the Insteon app?

Yes, your devices remain linked to the PLM and can be controlled by multiple apps simultaneously.

### What if I don't have a PLM?

You need an Insteon PowerLinc Modem (PLM) to communicate with Insteon devices. These are available as USB (2413U) or serial (2413S) versions.

---

Made with ❤️ and Rust
