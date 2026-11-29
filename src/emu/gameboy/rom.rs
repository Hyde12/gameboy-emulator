use std::{fs, io::Error};

use crate::emu::gameboy::{ROM_BANK_0, ROM_BANK_1, VRAM_START};

const EXT_RAM_SIZE: usize = 8192;

pub struct ROMData {
    pub data: Vec<u8>,
    pub boot_rom_data: Vec<u8>,
    pub title: String,
    pub cgb_flag: Option<u8>,
    pub external_ram: [u8; EXT_RAM_SIZE],
    pub boot_rom_finished: bool,
    pub ram_enable: bool,
    rom_size: u8,
    ram_size: u8,
    advanced_banking: bool,
    mbc_banks: (u8, u8, u8), // rom, ram
}

impl ROMData {
    pub fn new() -> Self {
        ROMData {
            data: Vec::new(),
            boot_rom_data: Vec::new(),
            title: String::new(),
            cgb_flag: None,
            external_ram: [0; EXT_RAM_SIZE],
            boot_rom_finished: false,
            ram_enable: false,
            advanced_banking: false,
            mbc_banks: (0, 1, 0),
            rom_size: 0,
            ram_size: 0,
        }
    }

    pub fn load_rom(&mut self, path: String) -> Result<(), Error> {
        self.boot_rom_data = fs::read("dmg_rom.bin")?;
        self.data = fs::read(path)?;

        self.read_rom_header();

        Ok(())
    }

    fn read_rom_header(&mut self) {
        self.rom_size = self.data[0x0148];
        self.ram_size = self.data[0x0149];
    }

    pub fn read_rom_data(&self, address: usize) -> u8 {
        match address {
            0x00..=0xFF if !self.boot_rom_finished => self.boot_rom_data[address],
            ROM_BANK_0..ROM_BANK_1 => self.data[(0x4000 * self.mbc_banks.0 as usize) + address],
            ROM_BANK_1..VRAM_START => {
                self.data[(0x4000 * self.mbc_banks.1 as usize) + (address - 0x4000)]
            }
            _ => unreachable!(),
        }
    }

    pub fn write_rom_logic(&mut self, address: usize, value: u8) {
        match address {
            0x0..=0x1FFF => {
                if (value & 0b0000_1111) == 0xA {
                    self.ram_enable = true;
                } else {
                    self.ram_enable = false;
                }
            }

            0x2000..=0x3FFF => {
                let bank: u8 = value & 0b0001_1111;

                if bank == 0 {
                    self.mbc_banks.1 = 1;
                    return;
                }

                self.mbc_banks.1 = bank & ((1 << (self.rom_size + 1)) - 1);
            }

            0x4000..=0x5FFF => {
                let bank = value & 0b11;

                if self.advanced_banking {
                    self.mbc_banks.0 = (bank << 5) | self.mbc_banks.0;
                }

                if self.rom_size >= 5 {
                    self.mbc_banks.1 = (bank << 5) | self.mbc_banks.0;
                }

                if self.ram_size >= 3 && self.advanced_banking {
                    self.mbc_banks.2 = bank;
                }
            }

            0x6000..=0x7FFF => self.advanced_banking = value & 0b0000_0001 == 1,
            _ => unimplemented!(),
        }
    }
}
