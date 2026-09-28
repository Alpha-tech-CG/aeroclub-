import { redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { fmtDateTime } from "@/lib/format";
import { markAllNotificationsReadAction, openNotificationAction } from "@/actions/notification-actions";
import { btnSecondary, Empty, PageHeader } from "@/components/ui";

export default async function NotificationsPage() {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");
  const notifications = await prisma.notification.findMany({
    where: { userId: user.id },
    orderBy: { createdAt: "desc" },
    take: 100,
  });
  const unread = notifications.filter((n) => !n.readAt).length;

  return (
    <div className="mx-auto max-w-3xl space-y-6 px-4 py-8">
      <PageHeader
        title="Notifications"
        subtitle={`${unread} non lue(s). Les emails ne sont pas encore envoyés (MVP) : tout arrive ici.`}
        actions={
          unread > 0 && (
            <form action={markAllNotificationsReadAction}>
              <button className={btnSecondary}>Tout marquer comme lu</button>
            </form>
          )
        }
      />
      {notifications.length === 0 ? (
        <Empty>Aucune notification pour le moment.</Empty>
      ) : (
        <ul className="space-y-2">
          {notifications.map((n) => (
            <li key={n.id}>
              <form action={openNotificationAction}>
                <input type="hidden" name="id" value={n.id} />
                <button
                  className={`w-full rounded-md border px-4 py-3 text-left text-sm hover:border-blue-600 ${
                    n.readAt ? "border-black/10 dark:border-white/10" : "border-blue-500/40 bg-blue-500/5"
                  }`}
                >
                  <span className="flex flex-wrap items-center justify-between gap-2">
                    <span className="font-medium">
                      {!n.readAt && <span className="mr-2 inline-block h-2 w-2 rounded-full bg-blue-600" />}
                      {n.title}
                    </span>
                    <span className="text-xs text-black/50 dark:text-white/50">{fmtDateTime.format(n.createdAt)}</span>
                  </span>
                  <span className="mt-1 block text-black/70 dark:text-white/70">{n.body}</span>
                </button>
              </form>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
