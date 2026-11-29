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
    rom_size: u8,
    mbc_banks: (u8, u8), // rom, ram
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
            mbc_banks: (1, 0),
            rom_size: 0,
        }
    }

    pub fn load_rom(&mut self, path: String) -> Result<(), Error> {
        self.boot_rom_data = fs::read("dmg_rom.bin")?;
        self.data = fs::read(path)?;

        self.read_rom_header();

        Ok(())
    }

    fn read_rom_header(&mut self) {
        match self.data[0x0147] {
            0 => {}

            // MBC1
            1 => {}
            _ => unimplemented!("Cartridge type not yet implemented."),
        }

        self.rom_size = self.data[0x0148];
    }

    pub fn read_rom_data(&self, address: usize) -> u8 {
        match address {
            0x00..=0xFF if !self.boot_rom_finished => self.boot_rom_data[address],
            ROM_BANK_0..ROM_BANK_1 => self.data[address],
            ROM_BANK_1..VRAM_START => {
                self.data[(0x4000 * self.mbc_banks.0 as usize) + (address - 0x4000)]
            }
            _ => unreachable!(),
        }
    }

    pub fn write_rom_logic(&mut self, address: usize, value: u8) {
        match address {
            0x0..=0x1FFF => {}
            0x2000..=0x3FFF => {
                let bank: u8 = value & 0b0001_1111;

                if bank == 0 {
                    self.mbc_banks.0 = 1;
                    return;
                }

                self.mbc_banks.0 = bank & ((1 << (self.rom_size + 1)) - 1);
            }
            _ => unimplemented!(),
        }
    }
}
