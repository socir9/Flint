import asyncio, json, statistics, time, importlib.util, sys
from datetime import UTC, datetime, timedelta
from sqlalchemy import event, select, text
from orbitchat.config import Settings
from orbitchat.db.models import User, UserProfile, CommunityServer, ServerMember, ServerRole, Channel, Permission, DEFAULT_MEMBER_PERMISSIONS, Message, Friendship, DirectConversation, DirectConversationParticipant, DirectCall
from orbitchat.db.session import Database
from orbitchat.core.ids import uuid7
from orbitchat.permissions.service import users_with_permission
from orbitchat.realtime.outbox import enqueue_events
from orbitchat.messages.service import MessageService
from orbitchat.communities.channel_service import ChannelService
from orbitchat.relationships.service import RelationshipService
from orbitchat.media.calls import DirectCallService

def old_class(module_name, filename, class_name):
    spec=importlib.util.spec_from_file_location(module_name,filename)
    module=importlib.util.module_from_spec(spec);sys.modules[module_name]=module;spec.loader.exec_module(module)
    return getattr(module,class_name)
OldRelationships=old_class('old_relationships','/evidence/relationships_before.py','RelationshipService')
OldCalls=old_class('old_calls','/evidence/calls_before.py','DirectCallService')

async def main():
    settings=Settings(environment='test')
    db=Database(settings)
    counts=[]
    def count(*args): counts.append(1)
    event.listen(db.engine.sync_engine, 'before_cursor_execute', count)
    output=[]
    try:
        async with db.sessions() as s:
            now=datetime.now(UTC)
            users=[User(id=uuid7(),username=f'bench{i:03}',normalized_username=f'bench{i:03}',display_name=f'bench{i:03}',password_hash='synthetic',created_at=now,updated_at=now) for i in range(100)]
            s.add_all(users); await s.flush()
            server=CommunityServer(id=uuid7(),owner_id=users[0].id,name='Benchmark',created_at=now,updated_at=now)
            s.add(server); await s.flush()
            s.add_all([ServerMember(id=uuid7(),server_id=server.id,user_id=u.id,joined_at=now) for u in users])
            s.add(ServerRole(server_id=server.id,name='everyone',position=0,permissions=DEFAULT_MEMBER_PERMISSIONS,managed=True,created_at=now,updated_at=now))
            channels=[Channel(id=uuid7(),server_id=server.id,type='text',name=f'bench{i}',position=i,is_private=False,created_at=now,updated_at=now) for i in range(20)]
            s.add_all(channels); await s.flush()
            for label, fn in [
                ('permission-fanout-100',lambda:users_with_permission(s,server_id=server.id,channel=channels[0],permission=Permission.VIEW_CHANNEL)),
                ('channel-list-20',lambda:ChannelService(s).list(users[1].id,server.id)),
                ('outbox-fanout-100',lambda:enqueue_events(s,recipient_user_ids={u.id for u in users},event_type='benchmark',occurred_at=now,data={})),
            ]:
                times=[]; queries=[]
                for _ in range(5):
                    counts.clear(); start=time.perf_counter(); await fn(); await s.flush(); times.append((time.perf_counter()-start)*1000); queries.append(len(counts))
                output.append({'case':label,'queries':queries,'median_ms':round(statistics.median(times),3)})
            s.add_all([UserProfile(user_id=u.id,created_at=now,updated_at=now) for u in users])
            for peer in users[1:26]:
                low,high=sorted((users[0].id,peer.id),key=str)
                s.add(Friendship(user_low_id=low,user_high_id=high,created_at=now))
                conversation=DirectConversation(id=uuid7(),direct_key=f'{low}:{high}',created_at=now,last_activity_at=now)
                s.add(conversation);await s.flush()
                s.add_all([DirectConversationParticipant(conversation_id=conversation.id,user_id=u,joined_at=now) for u in (low,high)])
                s.add(DirectCall(conversation_id=conversation.id,call_id=uuid7(),caller_id=low,state='ringing',expires_at=now+timedelta(seconds=90)))
            await s.flush()
            for label,fn in [
                ('friends-25-before',lambda:OldRelationships(s).list_friends(users[0].id)),
                ('friends-25-after',lambda:RelationshipService(s).list_friends(users[0].id)),
                ('conversations-25-before',lambda:OldRelationships(s).list_direct_conversations(users[0].id)),
                ('conversations-25-after',lambda:RelationshipService(s).list_direct_conversations(users[0].id)),
                ('calls-25-before',lambda:OldCalls(s,settings).list(users[0].id)),
                ('calls-25-after',lambda:DirectCallService(s,settings).list(users[0].id)),
            ]:
                times=[];queries=[]
                for _ in range(5):
                    counts.clear();start=time.perf_counter();await fn();await s.flush();times.append((time.perf_counter()-start)*1000);queries.append(len(counts))
                output.append({'case':label,'queries':queries,'median_ms':round(statistics.median(times),3)})
            s.add_all([Message(id=uuid7(),author_id=users[0].id,channel_id=channels[0].id,scope_key=f'c:{channels[0].id}',content='synthetic',created_at=now,idempotency_key=f'bench-{i}') for i in range(50000)])
            await s.flush()
            start=time.perf_counter()
            plan=(await s.execute(text('EXPLAIN (ANALYZE, BUFFERS) SELECT COUNT(id) FROM messages WHERE scope_key=:scope AND deleted_at IS NULL AND (author_id != :user OR author_id IS NULL)'),{'scope':f'c:{channels[0].id}','user':users[1].id})).scalars().all()
            output.append({'case':'unread-count-50000','plan':list(plan),'wall_ms':round((time.perf_counter()-start)*1000,3)})
            await s.rollback()
        print(json.dumps(output,indent=2))
    finally: await db.close()
asyncio.run(main())
