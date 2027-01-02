function divide(value: number, by: number): number { return Math.floor(value / by); }
const half = (value: number): number => divide(value, 2);
export { half };
