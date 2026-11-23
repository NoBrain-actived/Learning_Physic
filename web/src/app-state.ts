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

  commit(token: RequestToken, response: PhysicsResponse): boolean {
    if (token.revision !== this.revision || token.problem !== this.problem.trim()) return false;
    this.result = response;
    return true;
  }
}

