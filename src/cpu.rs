use crate::memory::Memory;
use crate::vm::PROGRAM_COUNTER_ADDR;
use std::cell::RefCell;
use std::rc::Rc;

pub struct Cpu {
    program_counter: usize,
    pub memory: Rc<RefCell<Memory>>,
}

impl Cpu {
    pub fn new(memory: Rc<RefCell<Memory>>) -> Self {
        Self {
            program_counter: 0x200,
            memory,
        }
    }

    #[inline(always)]
    fn execute_instruction(&mut self) {
        // needed to reduce borrow checker issues
        let pc = self.program_counter;
        let memory = &mut *self.memory.borrow_mut();

        // Fetch addresses of instruction operands
        let (addr_a, addr_b) = (memory.read_24_bits(pc), memory.read_24_bits(pc + 3));

        // Execute the assignment instruction
        memory[addr_b] = memory[addr_a];

        // Execute the jump instruction
        self.program_counter = memory.read_24_bits(pc + 6);
    }

    #[inline(always)]
    pub fn tick(&mut self) {
        // needed to reduce borrow checker issues
        let pc = {
            let memory = &*self.memory.borrow();
            memory.read_24_bits(PROGRAM_COUNTER_ADDR)
        };

        self.program_counter = pc;
        for _ in 0..65536 {
            self.execute_instruction();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{MEMORY_PADDING, MEMORY_SIZE};

    fn new_cpu() -> Cpu {
        let memory = Memory::new(MEMORY_SIZE + MEMORY_PADDING);
        Cpu::new(Rc::new(RefCell::new(memory)))
    }

    fn write_instruction(cpu: &Cpu, at: usize, a: usize, b: usize, jump: usize) {
        let mut mem = cpu.memory.borrow_mut();
        mem.write_24_bits(at, a);
        mem.write_24_bits(at + 3, b);
        mem.write_24_bits(at + 6, jump);
    }

    #[test]
    fn instruction_copies_byte_and_jumps() {
        let mut cpu = new_cpu();
        cpu.memory.borrow_mut()[0x1000] = 0xAB;
        write_instruction(&cpu, 0x200, 0x1000, 0x1001, 0x300);
        cpu.program_counter = 0x200;

        cpu.execute_instruction();

        assert_eq!(cpu.memory.borrow()[0x1001], 0xAB);
        assert_eq!(cpu.program_counter, 0x300);
    }

    #[test]
    fn tick_starts_from_program_counter_register() {
        let mut cpu = new_cpu();
        cpu.memory
            .borrow_mut()
            .write_24_bits(PROGRAM_COUNTER_ADDR, 0x400);
        cpu.memory.borrow_mut()[0x1000] = 0x5A;
        // Self-looping instruction at 0x400
        write_instruction(&cpu, 0x400, 0x1000, 0x1001, 0x400);

        cpu.tick();

        assert_eq!(cpu.memory.borrow()[0x1001], 0x5A);
        assert_eq!(cpu.program_counter, 0x400);
    }

    #[test]
    fn instruction_at_end_of_memory_does_not_panic() {
        let mut cpu = new_cpu();
        let pc = MEMORY_SIZE - 1;
        write_instruction(&cpu, pc, 0x1000, 0x1001, 0x200);
        cpu.program_counter = pc;

        cpu.execute_instruction();

        assert_eq!(cpu.program_counter, 0x200);
    }
}
