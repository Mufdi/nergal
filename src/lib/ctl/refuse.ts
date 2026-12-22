export function refuse(reason: string, message: string): Error {
  const error = new Error(message);
  error.name = reason;
  return error;
}
