use crate::memory::Memory;
use crate::vm::PROGRAM_COUNTER_ADDR;

pub const INSTRUCTIONS_PER_FRAME: usize = 65536;

pub struct Cpu {
    program_counter: usize,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            program_counter: 0x200,
        }
    }

    #[inline(always)]
    fn execute_instruction(&mut self, memory: &mut Memory) {
        let pc = self.program_counter;

        // Fetch addresses of instruction operands
        let (addr_a, addr_b) = (memory.read_24_bits(pc), memory.read_24_bits(pc + 3));

        // Execute the assignment instruction
        memory[addr_b] = memory[addr_a];

        // Execute the jump instruction
        self.program_counter = memory.read_24_bits(pc + 6);
    }

    #[inline(always)]
    pub fn tick(&mut self, memory: &mut Memory) {
        self.program_counter = memory.read_24_bits(PROGRAM_COUNTER_ADDR);
        for _ in 0..INSTRUCTIONS_PER_FRAME {
            self.execute_instruction(memory);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{MEMORY_PADDING, MEMORY_SIZE};

    fn new_memory() -> Memory {
        Memory::new(MEMORY_SIZE + MEMORY_PADDING)
    }

    fn write_instruction(mem: &mut Memory, at: usize, a: usize, b: usize, jump: usize) {
        mem.write_24_bits(at, a);
        mem.write_24_bits(at + 3, b);
        mem.write_24_bits(at + 6, jump);
    }

    #[test]
    fn instruction_copies_byte_and_jumps() {
        let mut cpu = Cpu::new();
        let mut mem = new_memory();
        mem[0x1000] = 0xAB;
        write_instruction(&mut mem, 0x200, 0x1000, 0x1001, 0x300);
        cpu.program_counter = 0x200;

        cpu.execute_instruction(&mut mem);

        assert_eq!(mem[0x1001], 0xAB);
        assert_eq!(cpu.program_counter, 0x300);
    }

    #[test]
    fn tick_starts_from_program_counter_register() {
        let mut cpu = Cpu::new();
        let mut mem = new_memory();
        mem.write_24_bits(PROGRAM_COUNTER_ADDR, 0x400);
        mem[0x1000] = 0x5A;
        // Self-looping instruction at 0x400
        write_instruction(&mut mem, 0x400, 0x1000, 0x1001, 0x400);

        cpu.tick(&mut mem);

        assert_eq!(mem[0x1001], 0x5A);
        assert_eq!(cpu.program_counter, 0x400);
    }

    #[test]
    fn instruction_at_end_of_memory_does_not_panic() {
        let mut cpu = Cpu::new();
        let mut mem = new_memory();
        let pc = MEMORY_SIZE - 1;
        write_instruction(&mut mem, pc, 0x1000, 0x1001, 0x200);
        cpu.program_counter = pc;

        cpu.execute_instruction(&mut mem);

        assert_eq!(cpu.program_counter, 0x200);
    }
}
