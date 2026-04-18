import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ProgressDto } from "../types";

type Lesson = {
  id: string;
  title: string;
  objective: string;
  suggested_prompts: string[];
};

type Topic = {
  id: string;
  title: string;
  lessons: Lesson[];
};

type Course = {
  id: string;
  title: string;
  topics: Topic[];
};

type Curriculum = {
  version: number;
  courses: Course[];
};

type Props = {
  onStartLesson: (context: string) => void;
  onError: (msg: string) => void;
};

export function TopicsView({ onStartLesson, onError }: Props) {
  const [data, setData] = useState<Curriculum | null>(null);
  const [progress, setProgress] = useState<ProgressDto[]>([]);

  const load = async () => {
    try {
      const c = await invoke<Curriculum>("get_curriculum");
      setData(c);
      const p = await invoke<ProgressDto[]>("get_progress");
      setProgress(p);
    } catch (e) {
      onError(String(e));
    }
  };

  useEffect(() => {
    void load();
  }, [onError]);

  const statusFor = (topicId: string, lessonId: string) => {
    const row = progress.find(
      (x) => x.topic_id === topicId && x.lesson_id === lessonId,
    );
    return row?.status ?? "not_started";
  };

  const setStatus = async (topicId: string, lessonId: string, status: string) => {
    try {
      await invoke("set_lesson_status", {
        topicId,
        lessonId,
        status,
      });
      await load();
    } catch (e) {
      onError(String(e));
    }
  };

  if (!data) return <div className="main chat-area">Loading topics…</div>;

  return (
    <div className="main topics-tree">
      <h2 style={{ marginTop: 0 }}>Topics (Calculus 1–3)</h2>
      {data.courses.map((course) => (
        <section key={course.id}>
          <h3>{course.title}</h3>
          {course.topics.map((topic) => (
            <div key={topic.id}>
              <h4>{topic.title}</h4>
              {topic.lessons.map((lesson) => (
                <div key={lesson.id} className="lesson-row">
                  <strong>{lesson.title}</strong>
                  <span style={{ color: "#8b949e", flex: "1 1 12rem" }}>
                    {lesson.objective}
                  </span>
                  <select
                    value={statusFor(topic.id, lesson.id)}
                    onChange={(e) =>
                      void setStatus(topic.id, lesson.id, e.target.value)
                    }
                  >
                    <option value="not_started">Not started</option>
                    <option value="in_progress">In progress</option>
                    <option value="done">Done</option>
                    <option value="review">Review</option>
                  </select>
                  <button
                    type="button"
                    className="new-thread-btn"
                    style={{ margin: 0 }}
                    onClick={() => {
                      const ctx =
                        `Context: The student opened lesson "${lesson.title}" in ${course.title} › ${topic.title}.\n` +
                        `Objective: ${lesson.objective}\n` +
                        `Ground explanations in this lesson unless they change topic.`;
                      onStartLesson(ctx);
                    }}
                  >
                    New chat
                  </button>
                </div>
              ))}
            </div>
          ))}
        </section>
      ))}
    </div>
  );
}
