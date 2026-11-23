import type { PhysicsResponse } from './types';

export type RequestToken = { revision: number; problem: string };

export class RequestGate {
  private revision = 0;
  private problem = '';
  result: PhysicsResponse | null = null;

  edit(problem: string): void {
    this.problem = problem;
    this.revision += 1;
    this.result = null;
  }

  begin(): RequestToken | null {
    const problem = this.problem.trim();
    return problem.length >= 15 && problem.length <= 6000 ? { revision: this.revision, problem } : null;
  }

  snapshot(): RequestToken {
    return { revision: this.revision, problem: this.problem.trim() };
  }

  owns(token: RequestToken): boolean {
    return token.revision === this.revision && token.problem === this.problem.trim();
  }

  commit(token: RequestToken, response: PhysicsResponse): boolean {
    if (!this.owns(token)) return false;
    this.result = response;
    return true;
  }
}

export async function ownedRequest<T>(gate: RequestGate, token: RequestToken, operation: () => Promise<T>): Promise<T | null> {
  const value = await operation();
  return gate.owns(token) ? value : null;
}

