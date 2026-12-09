export interface JobSnapshot {
  jobId: string;
  sequence: number;
  status: "queued" | "running" | "succeeded" | "failed" | "cancelled";
  completedSteps: number;
  totalSteps: number;
}

type JobListener = (snapshot: JobSnapshot) => void;

export interface JobPort {
  startDemo(receive: JobListener): Promise<JobSnapshot>;
  attach(jobId: string, receive: JobListener): Promise<JobSnapshot>;
  cancel(jobId: string): Promise<JobSnapshot>;
}
