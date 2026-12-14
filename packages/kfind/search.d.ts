import type {
  Match,
  ScopedSearchResult,
  SearchMatcher,
  SearchOptions,
  SearchQueryOptions,
  SourceOptions,
  SearchProgress,
} from "./generated/kfind.js";

export type {
  CandidatePlan,
  Match,
  MatchAtom,
  MatchOrigin,
  MatchPrecision,
  MatchRecovery,
  PrecisionAlternative,
  ScopedSearchResult,
  SearchMatcher,
  SearchOptions,
  SearchProgress,
  SearchSession,
  SearchQueryOptions,
  SourceOptions,
  Span,
} from "./generated/kfind.js";

export interface SearchEngine {
  compile(query: string, options?: SearchQueryOptions): Promise<SearchMatcher>;
  search(
    text: string,
    query: string,
    options?: SearchOptions,
  ): Promise<ScopedSearchResult>;
  free(): void;
}

export declare function createKfind(): Promise<SearchEngine>;

export declare function postgresSearch(
  matcher: SearchMatcher,
  fields: readonly string[],
  bound?: number,
  options?: Omit<SourceOptions, "limit" | "details">,
): ReturnType<SearchMatcher["postgresPredicate"]> & {
  visitMatches<Row extends object>(
    rows: AsyncIterable<Row> | Iterable<Row>,
    limit: number,
    emit: (row: Row, name: string, hit: Match) => boolean | void,
    signal?: AbortSignal,
  ): Promise<{
    documents: number;
    exhausted: boolean;
    verification: ReadonlySet<SearchProgress["verification"]>;
    presentationLimited: boolean;
    enumeration: SearchProgress["enumeration"];
  }>;
  page<Row extends object>(
    rows: AsyncIterable<Row> | Iterable<Row>,
    limit: number,
    visit: (
      row: Row,
      hits: readonly { name: string; result: ScopedSearchResult }[],
    ) => void | Promise<void>,
    signal?: AbortSignal,
  ): Promise<{
    documents: number;
    exhausted: boolean;
    verification: ReadonlySet<SearchProgress["verification"]>;
    presentationLimited: boolean;
  }>;
};
