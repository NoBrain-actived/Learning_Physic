import type { PhysicsResponse } from './types';

export type RequestToken = { readonly revision: number; readonly problem: string };

export class RequestGate {
  private revision = 0;
  private problem = '';
  result: PhysicsResponse | null = null;
  resultProblem = '';

  edit(problem: string): void {
    this.problem = problem;
    this.revision += 1;
    this.result = null;
    this.resultProblem = '';
  }

  begin(): RequestToken | null {
    const problem = this.problem.trim();
    return problem.length >= 15 && problem.length <= 6000 ? this.snapshot() : null;
  }

  snapshot(): RequestToken {
    return { revision: ++this.revision, problem: this.problem.trim() };
  }

  cancel(): void {
    this.revision += 1;
  }

  owns(token: RequestToken): boolean {
    return token.revision === this.revision;
  }

  commit(token: RequestToken, response: PhysicsResponse, originalProblem = token.problem): boolean {
    if (!this.owns(token)) return false;
    this.result = response;
    this.problem = this.resultProblem = response.problem ?? originalProblem;
    return true;
  }
}

export async function ownedRequest<T>(gate: RequestGate, token: RequestToken, operation: () => Promise<T>): Promise<T | null> {
  if (!gate.owns(token)) return null;
  const value = await operation();
  return gate.owns(token) ? value : null;
}

