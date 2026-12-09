export interface LibraryItem {
  id: string;
  title: string;
  kind: "note" | "pdf";
}

export interface LibraryPort {
  list(): Promise<readonly LibraryItem[]>;
}

export interface LibraryError {
  code: string;
  message: string;
}
