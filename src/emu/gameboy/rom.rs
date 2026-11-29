use std::{fs, io::Error};

use crate::emu::gameboy::{ROM_BANK_0, ROM_BANK_1, VRAM_START};

pub trait MBC {
    fn read_rom(&self, rom: &[u8], address: usize) -> u8;
    fn write_rom(&mut self, address: usize, value: u8);
    fn read_ram(&self, ram: &[u8], address: usize) -> u8;
    fn write_ram(&mut self, ram: &mut [u8], address: usize, value: u8);
}

pub struct ROMData {
    pub data: Vec<u8>,
    pub boot_rom_data: Vec<u8>,
    pub title: String,
    pub cgb_flag: Option<u8>,
    pub external_ram: [u8; 131072],
    pub boot_rom_finished: bool,
    mbc: Box<dyn MBC>,
}

impl ROMData {
    pub fn new() -> Self {
        ROMData {
            data: Vec::new(),
            boot_rom_data: Vec::new(),
            title: String::new(),
            cgb_flag: None,
            external_ram: [0; 131072],
            boot_rom_finished: false,
            mbc: Box::new(NoMBC),
        }
    }

    pub fn load_rom(&mut self, path: String) -> Result<(), Error> {
        self.boot_rom_data = fs::read("dmg_rom.bin")?;
        self.data = fs::read(path)?;

        self.read_rom_header();

        Ok(())
    }

    fn read_rom_header(&mut self) {
        let mbc_type = self.data[0x0147];
        let rom_size = self.data[0x0148];
        let ram_size = self.data[0x0149];

        self.mbc = match mbc_type {
            0x00 => Box::new(NoMBC),
            0x01..=0x03 => Box::new(MBC1::new(rom_size, ram_size)),
            0x0F..=0x13 => Box::new(MBC3::new()),
            _ => panic!("Unsupported MBC type: {:#04X}", mbc_type),
        };
    }

    pub fn read_rom_data(&self, address: usize) -> u8 {
        if (0x00..=0xFF).contains(&address) && !self.boot_rom_finished {
            return self.boot_rom_data[address];
        }

        self.mbc.read_rom(&self.data, address)
    }

    pub fn write_rom_logic(&mut self, address: usize, value: u8) {
        self.mbc.write_rom(address, value);
    }

    pub fn read_ram_data(&self, address: usize) -> u8 {
        self.mbc.read_ram(&self.external_ram, address)
    }

    pub fn write_ram_data(&mut self, address: usize, value: u8) {
        self.mbc.write_ram(&mut self.external_ram, address, value);
    }
}

pub struct NoMBC;

impl MBC for NoMBC {
    fn read_rom(&self, rom: &[u8], address: usize) -> u8 {
        rom[address]
    }
    fn write_rom(&mut self, _address: usize, _value: u8) {}
    fn read_ram(&self, _ram: &[u8], _address: usize) -> u8 {
        0xFF
    }
    fn write_ram(&mut self, _ram: &mut [u8], _address: usize, _value: u8) {}
}

pub struct MBC1 {
    rom_size: u8,
    ram_size: u8,
    ram_enable: bool,
    advanced_banking: bool,
    mbc_banks: (u8, u8, u8),
}

impl MBC1 {
    pub fn new(rom_size: u8, ram_size: u8) -> Self {
        Self {
            rom_size,
            ram_size,
            ram_enable: false,
            advanced_banking: false,
            mbc_banks: (0, 1, 0),
        }
    }
}

impl MBC for MBC1 {
    fn read_rom(&self, rom: &[u8], address: usize) -> u8 {
        match address {
            ROM_BANK_0..ROM_BANK_1 => rom[(0x4000 * self.mbc_banks.0 as usize) + address],
            ROM_BANK_1..VRAM_START => {
                rom[(0x4000 * self.mbc_banks.1 as usize) + (address - 0x4000)]
            }
            _ => unreachable!(),
        }
    }

    fn write_rom(&mut self, address: usize, value: u8) {
        match address {
            0x0..=0x1FFF => {
                if (value & 0b0000_1111) == 0xA {
                    self.ram_enable = true;
                } else {
                    self.ram_enable = false;
                }
            }

            0x2000..=0x3FFF => {
                let mut bank: u8 = value & 0b0001_1111;

                if bank == 0 {
                    bank = 1;
                }

                let full_bank = (self.mbc_banks.1 & 0b0110_0000) | bank;
                self.mbc_banks.1 = full_bank & ((1 << (self.rom_size + 1)) - 1);
            }

            0x4000..=0x5FFF => {
                let bank = value & 0b11;

                if self.advanced_banking {
                    self.mbc_banks.0 = (bank << 5) & ((1 << (self.rom_size + 1)) - 1);
                }

                if self.rom_size >= 5 {
                    let low_bits = self.mbc_banks.1 & 0b0001_1111;
                    self.mbc_banks.1 = ((bank << 5) | low_bits) & ((1 << (self.rom_size + 1)) - 1);
                }

                if self.ram_size >= 3 && self.advanced_banking {
                    self.mbc_banks.2 = bank;
                }
            }

            0x6000..=0x7FFF => {
                self.advanced_banking = (value & 0b0000_0001) == 1;

                if !self.advanced_banking {
                    self.mbc_banks.0 = 0;
                    self.mbc_banks.2 = 0;
                } else {
                    let upper = (self.mbc_banks.1 >> 5) & 0b11;
                    self.mbc_banks.0 = (upper << 5) & ((1 << (self.rom_size + 1)) - 1);
                    if self.ram_size >= 3 {
                        self.mbc_banks.2 = upper;
                    }
                }
            }

            _ => unimplemented!(),
        }
    }

    fn read_ram(&self, ram: &[u8], address: usize) -> u8 {
        if !self.ram_enable || self.ram_size == 0 {
            return 0xFF;
        }

        let ram_len = if self.ram_size == 1 { 2048 } else { 32768 };
        let offset = (self.mbc_banks.2 as usize * 8192) + (address & 0x1FFF);
        ram[offset % ram_len]
    }

    fn write_ram(&mut self, ram: &mut [u8], address: usize, value: u8) {
        if !self.ram_enable || self.ram_size == 0 {
            return;
        }

        let ram_len = if self.ram_size == 1 { 2048 } else { 32768 };
        let offset = (self.mbc_banks.2 as usize * 8192) + (address & 0x1FFF);
        ram[offset % ram_len] = value;
    }
}

pub struct MBC3 {
    ram_timer_enable: bool,
    mbc_banks: (u8, u8),
    prev_latch_is_zero: bool,
}

impl MBC3 {
    pub fn new() -> Self {
        Self {
            ram_timer_enable: false,
            mbc_banks: (1, 0),
            prev_latch_is_zero: false,
        }
    }
}

impl MBC for MBC3 {
    fn read_rom(&self, rom: &[u8], address: usize) -> u8 {
        match address {
            ROM_BANK_0..ROM_BANK_1 => rom[address],
            ROM_BANK_1..VRAM_START => {
                rom[(0x4000 * self.mbc_banks.0 as usize) + (address - 0x4000)]
            }
            _ => unreachable!(),
        }
    }

    fn write_rom(&mut self, address: usize, value: u8) {
        match address {
            0..=0x1FFF => {
                let value = (value & 0x0F);
                if value == 0x0A {
                    self.ram_timer_enable = true
                } else if value == 0 {
                    self.ram_timer_enable = false
                }
            }

            0x2000..=0x3FFF => self.mbc_banks.0 = if value == 0 { 1 } else { value & 0x7F },

            0x4000..=0x5FFF => self.mbc_banks.1 = value,
            0x6000..0x7FFF => {
                if value == 0 {
                    self.prev_latch_is_zero = true;
                    return;
                } else if value == 1 && self.prev_latch_is_zero {
                }

                self.prev_latch_is_zero = false;
            }
            _ => unreachable!(),
        }
    }

    fn read_ram(&self, ram: &[u8], address: usize) -> u8 {
        match self.mbc_banks.1 {
            0..=0x07 => {
                if !self.ram_timer_enable {
                    return 0xFF;
                }

                ram[(0x2000 * self.mbc_banks.1 as usize) + (address)]
            }
            08..=0x0C => 0xFF,
            _ => unimplemented!(),
        }
    }

    fn write_ram(&mut self, ram: &mut [u8], address: usize, value: u8) {
        match self.mbc_banks.1 {
            0..=0x07 => {
                if !self.ram_timer_enable {
                    return;
                }

                ram[(0x2000 * self.mbc_banks.1 as usize) + (address)] = value
            }
            08..=0x0C => {}
            _ => unimplemented!(),
        }
    }
}
